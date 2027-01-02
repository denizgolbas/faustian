//! The hub's side of the team socket ([`crate::team`]): every agent chat's token for each
//! session (on the team or not, as in v2), and the ops its agent calls through `faustiand mcp`.
//! Whom it reaches is [`crate::reach`]'s: its own chat, those on its work (the team's among
//! them) and others as the user's setting says.
//!
//! - `team.list {}` → `{chats: [{chat, nickname, state, account, folder, closed, you, starred,
//!   important, team, canMessage, sameWork?, options?, startedBy?}]}`: the team chats (started
//!   with the team on; `options`: their settings as `chat.page` gives them) and every other open
//!   chat of this computer, each with whether the caller may reach it and why it is on the same
//!   work ([`crate::reach`], by the user's setting: `reach.set`, the app's only). Of a chat
//!   outside the team nothing written in it: its name, folder, account, state and marks only.
//! - `team.send {chat, text, wait?, timeoutSeconds?}` → `{messageId, chat, nickname, status}`:
//!   the text goes to another open chat as a message, its user item saying whose
//!   (`label`: the sender's nickname, `from`: its key), waiting its turn as the user's would
//!   (never into a running turn). The turn that takes it answers it: the answer comes back to
//!   the sender as a message the same way; with `wait`, in this call (`status: "answered"`,
//!   `answer`) when it comes within `timeoutSeconds`, else as a message (`status: "waiting"`);
//!   when the chat's agent cannot be started (again), at once `status: "not_started"` with `why`
//!   (the start's notice code), the message still waiting there ([`Hub::team_not_started`]).
//!   Refused: `team_own_chat {}`, `team_closed {chat}`, `team_empty {}`, `team_too_long {max}`,
//!   `team_hops {max}` (the chat says the chain stopped), `team_rate {max, seconds}`,
//!   `team_pending {max}`, `team_circle {chat}` (that chat waits for this one's answer). To a
//!   chat on the caller's work (plan/18 `mcp.sameWorkFree` on, the default): none of
//!   `team_hops`, `team_rate`, `team_pending` (and the chain's count does not grow), only the
//!   loop guard `team_same_work_hourly {max}` (`agents.sameWorkHourly` messages to chats on its
//!   work in an hour, until the user writes to it), as v2's `sameWorkCharge`. A chat
//!   the user stops, closes or deletes cuts its chain: what it waits for ends at once
//!   (`team_stopped {chat}`, `team_closed {chat}`), what it sent that has not gone is dropped,
//!   and no answer comes back to it; a message the user takes back says so (`team_taken_back
//!   {chat}`).
//! - `team.read {chat, before?, limit?, maxChars?}` (v2's `chat.read` arguments) → `{chat,
//!   nickname, state, items: [{at, kind, text|title, from?}], total, nextBefore, more}`: a page
//!   of a chat, newest last, ending before position `before` (the end when not given; `at` is
//!   an item's position, `total` how many the chat has): its user and agent texts (a message
//!   another agent or the hub wrote says `from`) and the titles of its tool calls; never a
//!   permission question, an attachment or a kept image's place. The question its agent waits
//!   on (the latest open one) is the page's `permission {id, title, detail, toolKind?, options:
//!   [{id, label, kind}]}`, as v2's, for an outside client with the permissions grant (`id` is
//!   the item it answers with `answer_permission`) and the user's own `chat.read`; never for
//!   another agent, which answers none (what the question is about stays the user's). `limit` positions (20 when
//!   not given, at most [`limits::READ_LIMIT`]), each text cut at `maxChars` characters (2000
//!   when not given) as v2 cuts it, and at most [`limits::READ_CHARS`] in all; `nextBefore` (null
//!   at the start) is the `before` of the page before it, and `more` says there is one.
//!
//! An op naming a chat the caller may not reach is refused `reach_refused {chat}` (the user lets
//! agents reach only their own work); one the user is to be asked about waits while a card asks
//! the user in that chat, and runs once the user lets it, or is refused `reach_denied`,
//! `reach_no_answer`, `reach_asking` ([`ask`]); one that does not exist `team_unknown_chat
//! {chat}`.
//!
//! - `team.start {account, folder, prompt?, nickname?, model?, effort?, mode?, wait?,
//!   timeoutSeconds?}` (v2's `start_agent`: the account and the folder named) → `{messageId,
//!   chat, nickname, status}` as `team.send`, or `{chat, nickname}` without a first message (the
//!   chat starts and waits): a new chat named
//!   `nickname` (Chat N when not given), on `model`, `effort` and `mode` (set before its first
//!   message, as `agent.start` sets them: one its agent does not offer, and a mode that acts
//!   without asking, is said in the new chat and not set), with `account` (its id or name) when
//!   it is of the caller's own account group (v2's rule), on the
//!   team when the caller is, in its folder or one inside it, or in a known project (a folder the hub's chats work
//!   in) itself (`folder`: a full path, or one inside the caller's folder; checked on the real
//!   paths), never in Faustian's data, nor in the computer's root or the home unless it works
//!   there itself ([`Never`]), started by it (`startedBy {chat, name}`, a `started_by {name,
//!   chat}` notice);
//!   `prompt` (any but an empty one, spaces too, as v2) goes to it as the caller's team
//!   message, and only then counts in the rate. Refused as `team.send` (`team_too_long`,
//!   `team_hops`, `team_rate` with a prompt), and `team_folder_outside {folder}`, the folder
//!   refusals of `agent.start` (`folder_missing {folder}`, …), `team_children {max}`,
//!   `team_depth {max}`, `team_busy {max}`, `team_starter_closed {}` (the chat that started
//!   the caller is closed or deleted), `nickname_taken {nickname}`, `nickname_too_long {max}`,
//!   `team_start_failed {error}`, `team_no_account {account}`,
//!   `team_account_group {account, group, yours, may}` (an account of another group: v2's words,
//!   naming both groups and the accounts it may use). A start on the caller's work (in its
//!   folder or one inside it, or in its item's project, with `mcp.sameWorkFree` on) counts in
//!   no chain and no rate: only the loop guards `team_same_work_starts {max}`
//!   (`agents.sameWorkStarts` in an hour) and, with a prompt, `team_same_work_hourly {max}`.
//!   Refused `team_group_running {max}` while `agents.groupRunning` agents (plan/18, 12 by
//!   default) are at work (starting, in a turn, or asking) on the work it goes into: its item's
//!   project when the folder is in it, else the folder's tree (v2's `groupHold`).
//!   A start past the deepest chain ([`limits::DEPTH`]) asks the user first with plan/18's
//!   `agents.nestedStart` "ask" (its default): a `more_items` card in the caller's chat with
//!   `what: "nested"` (v2's `mcpMoreNested`, [`more`]); allowed, the start runs again and the
//!   chat is not asked again; denied or unanswered, and with "no", `team_depth {max}`.
//!
//! - `team.wait` (`wait_reply`), `team.stopTurn` (`stop`), `team.flag` (`set_chat_flag`),
//!   `team.accounts` (`list_accounts`), `team.option` (`set_chat_option`) and
//!   `team.createProject` (`create_project`): see [`tools`]; `team.createItems`
//!   (`create_items`) and `team.updateItems` (`update_items`): see [`more`].
//!
//! Every op is refused `team_off {}` once the caller's token opens nothing.
//!
//! The user's ops (the hub's own socket): `chat.team {chat, on}` puts a chat on the team (on the
//! team's work at once) or off it (its token opens nothing at once, its chain is cut as when it
//! is closed, and its next session's tools are a chat's outside the team); `team.stop {chat}` stops a chat and every open chat its
//! agents started, down the chain: their turns stop, their chains are cut, their team is off.
//!
//! Its limits are [`crate::team::limits`]; a chain of agents' messages is counted as
//! [`crate::team`] says.

pub(super) mod ask;
pub(super) mod limit;
mod link;
pub(super) mod more;
mod tools;
pub(super) use tools::{option_asks, running};

use super::{Entry, Hub, Waiting, bad, cancel_perms, check_folder, set_waiting};
use crate::chats::Notice;
use crate::reach;
use crate::team::{self, LINE_MAX, limits};
use faustian_hub_wire::{HubError, Listener};
use faustian_link::discover::Address;
use faustian_link::transport::BoxIo;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncWriteExt, BufReader, WriteHalf};
use tokio::sync::oneshot;

/// Who a waiting message came from (another agent's chat), and the team message it is when an
/// answer is due (none: it is an answer).
pub(super) struct From {
    pub key: String,
    pub name: String,
    pub msg: Option<u64>,
}

type Waiter = oneshot::Sender<Result<Value, Notice>>;

/// A team message waiting for its answer.
struct Pending {
    from: String,
    to: String,
    hops: u32,
    /// The `send_message` call waiting for it (`wait`).
    waiter: Option<Waiter>,
}

/// The team messages waiting for their answers (locked after the chats, never before).
#[derive(Default)]
pub(super) struct State {
    next: u64,
    pending: HashMap<u64, Pending>,
    /// The answers to an outside client's messages that no call waited for, kept for its
    /// `wait_reply` an hour (v2's `KEEP_REPLY`): it has no chat to get them in.
    kept: HashMap<u64, (Value, std::time::Instant)>,
    /// What the chats' peers were last made from ([`set_peers`]).
    pub(super) peers_seen: Option<u64>,
}

/// How long an answer no call waited for is kept for an outside client (v2: an hour).
const KEEP_REPLY: Duration = Duration::from_secs(60 * 60);

/// The `me` of an outside client: `client:<id>`, never a chat's key.
fn client_key(id: &str) -> String {
    format!("client:{id}")
}

fn is_client(me: &str) -> bool {
    me.starts_with("client:")
}

impl State {
    /// Whether a `send_message` call waits for `to`'s answer (the chat does not sleep then).
    pub(super) fn awaited(&self, to: &str) -> bool {
        self.pending
            .values()
            .any(|p| p.waiter.is_some() && p.to == to)
    }

    /// Whether `from` waits, through a chain of waiting calls, for `to`'s answer.
    fn waits_for(&self, from: &str, to: &str) -> bool {
        let mut seen = vec![from.to_string()];
        let mut at = 0;
        while at < seen.len() {
            let now = seen[at].clone();
            at += 1;
            for p in self
                .pending
                .values()
                .filter(|p| p.waiter.is_some() && p.from == now)
            {
                if p.to == to {
                    return true;
                }
                if !seen.contains(&p.to) {
                    seen.push(p.to.clone());
                }
            }
        }
        false
    }
}

/// What a team op answers: now, or once a team message's answer comes (`wait`).
pub(super) enum Answer {
    Now(Value),
    Wait {
        rx: oneshot::Receiver<Result<Value, Notice>>,
        seconds: u64,
        sent: Value,
    },
    /// Once the hub's work for it is done (an agent's answer, say).
    Later(std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value, Notice>> + Send>>),
}

/// What the agent gets for a waiting message: another agent's says whose it is.
pub(super) fn prompt_text(w: &Waiting) -> String {
    match &w.from {
        // An outside client's words go as written, as v2 gave them (its name is the item's
        // label in the chat).
        Some(f) if f.msg.is_some() && is_client(&f.key) => w.text.clone(),
        Some(f) if f.msg.is_some() => format!(
            "[A message from {} ({}), another agent in Faustian; your answer goes back to it.]\n{}",
            f.name, f.key, w.text
        ),
        Some(f) => format!(
            "[The answer from {} ({}) to your message.]\n{}",
            f.name, f.key, w.text
        ),
        None => w.text.clone(),
    }
}

/// The turn answered a team message: its answer goes back once the turn is over.
pub(super) fn answer_out(e: &mut Entry, answer: String) {
    if let Some(msg) = e.session.turn_msg.take() {
        e.session.reply_out = Some((msg, answer));
    }
}

pub(super) fn taken_back(chat: &str) -> Notice {
    Notice::new(
        "team_taken_back",
        json!({"chat": chat}),
        format!("The user took your message back in {chat} before it went."),
    )
}

fn stopped(chat: &str) -> Notice {
    Notice::new(
        "team_stopped",
        json!({"chat": chat}),
        format!("The user stopped {chat}: its chain of messages ends here."),
    )
}

fn closed(chat: &str) -> Notice {
    Notice::new(
        "team_closed",
        json!({"chat": chat}),
        format!("{chat} is closed; only the user opens it again."),
    )
}

/// The chain of agents' messages stopped at the most allowed: the chat says so.
fn chain_stopped(e: &mut Entry) -> Notice {
    let max = limits::hops();
    let n = Notice::new(
        "team_hops",
        json!({"max": max}),
        format!(
            "The agents' messages stopped here: {max} in a row is the most. Write to the agent to go on."
        ),
    );
    e.chat.notice(&n);
    n
}

/// A message waits in `e` and its agent starts if it has none (as `chat.send`).
fn wake(hub: &Arc<Hub>, e: &mut Entry) {
    if e.session.agent.is_none() && matches!(e.chat.state.as_str(), "idle" | "failed") {
        hub.start_again(e);
    }
}

/// A message's text, or why it is none (`send_message`'s text).
fn check_text(text: &str) -> Result<(), Notice> {
    if text.trim().is_empty() {
        return Err(Notice::new(
            "team_empty",
            json!({}),
            "The message has no text.",
        ));
    }
    check_length(text)
}

/// A message no longer than [`limits::TEXT_MAX`] (`send_message`'s text, `start_agent`'s
/// prompt).
fn check_length(text: &str) -> Result<(), Notice> {
    if text.encode_utf16().count() > limits::TEXT_MAX {
        let max = limits::TEXT_MAX;
        return Err(Notice::new(
            "team_too_long",
            json!({"max": max}),
            format!("A message is at most {max} characters."),
        ));
    }
    Ok(())
}

/// A start's first message (`prompt`), no longer than a message; none when it is not given or
/// is empty: the chat starts and waits. As v2's `agent.start` (`if (m.prompt)`): one of spaces
/// only is a first message too, and goes.
fn first_message(args: &Map<String, Value>) -> Result<Option<&str>, Notice> {
    match args.get("prompt").and_then(Value::as_str) {
        Some(text) if !text.is_empty() => check_length(text).map(|()| Some(text)),
        _ => Ok(None),
    }
}

/// Counts a message of `e` (a start's first message is one), or refuses it past the rate.
fn count_sent(e: &mut Entry) -> Result<(), Notice> {
    if team::may_send(&mut e.session.team_sent, Instant::now()) {
        return Ok(());
    }
    let (max, seconds) = (limits::RATE, limits::RATE_SECONDS);
    Err(Notice::new(
        "team_rate",
        json!({"max": max, "seconds": seconds}),
        format!(
            "A chat sends at most {max} messages (a start's first message among them) in {seconds} s."
        ),
    ))
}

/// A message to a chat on the sender's work (`sent`: the times of the last hour's), as v2's
/// `sameWorkCharge`: past `max` in an hour it looks like a loop and is refused until the user
/// writes to the chat (which forgets them).
fn count_same(sent: &mut VecDeque<Instant>, max: usize) -> Result<(), Notice> {
    if held_an_hour(sent, max) {
        return Err(Notice::new(
            "team_same_work_hourly",
            json!({"max": max}),
            format!(
                "You have sent {max} messages to agents on your work in the last hour, which looks like a loop; Faustian holds more until the user writes to your chat."
            ),
        ));
    }
    Ok(())
}

/// An agent started on the starter's work (`started`: the last hour's), as v2's
/// `SAME_WORK_STARTS`: past `max` in an hour it is refused until the user writes to the chat.
fn count_same_start(started: &mut VecDeque<Instant>, max: usize) -> Result<(), Notice> {
    if held_an_hour(started, max) {
        return Err(Notice::new(
            "team_same_work_starts",
            json!({"max": max}),
            format!(
                "You have started {max} agents in the last hour, which looks like a loop; Faustian holds more until the user writes to your chat."
            ),
        ));
    }
    Ok(())
}

/// Whether `times` holds `max` in the last hour already (then nothing is counted); else now is.
fn held_an_hour(times: &mut VecDeque<Instant>, max: usize) -> bool {
    let now = Instant::now();
    let hour = std::time::Duration::from_secs(3600);
    while times
        .front()
        .is_some_and(|t| now.saturating_duration_since(*t) >= hour)
    {
        times.pop_front();
    }
    if times.len() >= max {
        return true;
    }
    times.push_back(now);
    false
}

/// The key of the chat that started `e`, if an agent did.
fn starter(e: &Entry) -> Option<&str> {
    e.chat.started_by.as_ref().and_then(|b| b["chat"].as_str())
}

pub(super) use crate::agent_folder::{Never, Outside};

/// The folder a started chat works in: `asked` (a full path, or one inside `base`; `base`
/// itself when empty), as its real path: `base` itself, one inside it (when `base` is not the
/// root or the home), or one of the `known` folders (those the hub's chats work in: the
/// projects the user works in) itself; never Faustian's own data, nor the root or the home
/// unless that is `base` ([`Never`]): [`crate::agent_folder::check`]'s rule.
fn inside(base: &str, asked: &str, known: &[String], never: &Never) -> Result<String, Notice> {
    let base = Path::new(base);
    let want = if asked.is_empty() {
        base.to_path_buf()
    } else if Path::new(asked).is_absolute() {
        PathBuf::from(asked)
    } else {
        base.join(asked)
    };
    check_folder(&want)?;
    let shown = if asked.is_empty() {
        want.to_string_lossy().into_owned()
    } else {
        asked.to_string()
    };
    let outside = |why: &str| {
        Notice::new(
            "team_folder_outside",
            json!({"folder": shown}),
            format!("\"{shown}\" {why}"),
        )
    };
    let elsewhere = "is neither inside your folder nor a known project; a chat you start works in your folder, one inside it, or a folder the user's chats work in (a known project).";
    let Ok(real) = std::fs::canonicalize(&want) else {
        return Err(outside(elsewhere));
    };
    match crate::agent_folder::check(base, &real, known, never) {
        Ok(()) => {}
        Err(Outside::Data) => {
            return Err(outside(
                "is Faustian's own data (the accounts' sign-ins are there): an agent starts no agents there.",
            ));
        }
        Err(Outside::Broad) => {
            return Err(outside(
                "is the computer's root or the home folder: an agent starts agents there only when it works there itself.",
            ));
        }
        Err(Outside::Elsewhere) => return Err(outside(elsewhere)),
    }
    Ok(plain(real))
}

/// A real path as a folder is given: on Windows without the `\\?\` that `canonicalize` puts
/// before it ([`crate::places::plain`]).
fn plain(p: PathBuf) -> String {
    crate::places::plain(p).to_string_lossy().into_owned()
}

/// The account row `asked` names: its id, its name, or "<tool> · <name>", any case.
fn account_named<'a>(rows: &'a [Value], asked: &str) -> Result<&'a Value, Notice> {
    let wanted = asked.to_lowercase();
    let named = |r: &Value| {
        let label = r["label"].as_str().unwrap_or("");
        let tool = r["toolName"].as_str().unwrap_or("");
        r["id"] == asked
            || label.to_lowercase() == wanted
            || format!("{tool} · {label}").to_lowercase() == wanted
    };
    rows.iter().find(|r| named(r)).ok_or_else(|| {
        Notice::new(
            "team_no_account",
            json!({"account": asked}),
            format!("There is no account {asked:?} (list_accounts gives them)."),
        )
    })
}

/// A team start's chat that did not open, as its caller is told.
fn start_failed(e: HubError) -> Notice {
    let detail = e.detail.unwrap_or_default();
    let args = detail.get("args").cloned().unwrap_or_default();
    match detail.get("code").and_then(Value::as_str) {
        Some("nickname_taken") => Notice::new("nickname_taken", args, e.message),
        Some("nickname_too_long") => Notice::new("nickname_too_long", args, e.message),
        Some("account_parallel_full") => Notice::new("account_parallel_full", args, e.message),
        _ => Notice::new(
            "team_start_failed",
            json!({"error": e.message}),
            format!("The chat could not start: {}", e.message),
        ),
    }
}

impl Hub {
    /// `team.limits` (`get_limits`): the limit registry as `limits.list` gives it, every row or
    /// the one named (`key`).
    fn team_limits(&self, args: &Map<String, Value>) -> Result<Answer, Notice> {
        self.limits_list(args).map(Answer::Now).map_err(|_| {
            let key = args.get("key").cloned().unwrap_or(Value::Null);
            Notice::new(
                "team_no_limit",
                json!({"key": key}),
                format!("There is no limit {key}; get_limits with no key lists them all."),
            )
        })
    }
}

/// A v2 tool whose op v3 does not have yet ([`crate::mcp::NOT_YET`]): `not_yet {tool, item}`.
fn not_yet(op: &str) -> Notice {
    let (tool, item, words) = crate::mcp::not_yet_notice(op).expect("an op of NOT_YET");
    Notice::new("not_yet", json!({"tool": tool, "item": item}), words)
}

fn team_off() -> Notice {
    Notice::new(
        "team_off",
        json!({}),
        "This chat may not use the team tools now: it was closed, its session ended, or Faustian started again.",
    )
}

fn unknown_chat(chat: &str) -> Notice {
    Notice::new(
        "team_unknown_chat",
        json!({"chat": chat}),
        format!("There is no chat {chat:?}; list_chats gives them."),
    )
}

/// The chat `name` names, as v2's hub found it: its key, else its whole nickname, else its
/// nickname's last word (as `@Name:` lines have it), the nicknames in any case. A name two chats
/// share is refused, naming both (link-hub 15, 16); when some of them are open, only those count.
fn find<'a>(chats: &'a BTreeMap<String, Entry>, name: &str) -> Result<&'a Entry, Notice> {
    let text = name.trim();
    if let Some(e) = chats.get(text) {
        return Ok(e);
    }
    let low = text.to_lowercase();
    let mut hits: Vec<&Entry> = chats
        .values()
        .filter(|e| e.chat.nickname.to_lowercase() == low)
        .collect();
    if hits.is_empty() {
        hits = chats
            .values()
            .filter(|e| {
                e.chat
                    .nickname
                    .split_whitespace()
                    .last()
                    .is_some_and(|w| w.to_lowercase() == low)
            })
            .collect();
    }
    // A closed chat of the same name does not make an open one's name ambiguous.
    if hits.len() > 1 && hits.iter().any(|e| !e.chat.closed) {
        hits.retain(|e| !e.chat.closed);
    }
    match hits.as_slice() {
        [] => Err(unknown_chat(text)),
        [e] => Ok(e),
        many => Err(Notice::new(
            "team_ambiguous_chat",
            json!({"chat": text, "chats": many.iter().map(|e| e.chat.key.as_str()).collect::<Vec<_>>()}),
            format!(
                "{text:?} names {} chats: {}; give its key.",
                many.len(),
                many.iter()
                    .map(|e| format!("{} ({})", e.chat.nickname, e.chat.key))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        )),
    }
}

/// The chat `token` is the token of: an open chat whose session gave it (every agent chat gets
/// one, [`Hub::team_servers`]).
fn caller(chats: &BTreeMap<String, Entry>, token: &str) -> Option<String> {
    if token.is_empty() {
        return None;
    }
    chats
        .values()
        .find(|e| {
            !e.chat.closed
                && e.session.agent.is_some()
                && e.session
                    .team_token
                    .as_deref()
                    .is_some_and(|t| team::same_token(t, token))
        })
        .map(|e| e.chat.key.clone())
}

/// The chat an op names (its key or nickname), when the caller `me` may reach it
/// ([`crate::reach::can_message`] by the user's setting, and what the user said on cards,
/// `seen`): its own chat, one on the same work, one the user let it reach, or any other as the
/// setting says. Refused `reach_refused {chat}` (the setting lets agents reach only the same
/// work), `reach_denied {chat}` and `reach_asking {chat}` ([`ask`]), `team_unknown_chat {chat}`
/// when there is none; [`ASK`] `{chat}` when the user is to be asked ([`Hub::team_call`] asks).
fn target<'a>(
    chats: &'a BTreeMap<String, Entry>,
    me: &str,
    seen: &ask::Seen,
    name: &str,
) -> Result<&'a Entry, Notice> {
    let e = find(chats, name)?;
    let key = e.chat.key.as_str();
    // An outside client reaches every chat its grants let it (v2 had no reach rule for one).
    if key == me || is_client(me) {
        return Ok(e);
    }
    let views: Vec<reach::Chat> = chats.values().map(view).collect();
    let mine = chats.get(me).map(view).ok_or_else(team_off)?;
    let p = crate::reach_file::pair(me, key);
    match reach::can_message(seen.setting, seen.same.free, &views, &mine, &view(e)) {
        Value::Bool(true) => Ok(e),
        _ if seen.open.contains(&p) => Ok(e),
        Value::Bool(false) => Err(Notice::new(
            "reach_refused",
            json!({"chat": key}),
            format!(
                "{key} is not on your work, and the user lets agents reach only chats on their \
                 own work. Ask the user to pass your words on."
            ),
        )),
        _ => match ask::refusal(key, seen, &p) {
            Some(n) => Err(n),
            None => Err(Notice::new(
                ASK,
                json!({"chat": key}),
                format!("The user is to be asked whether you may reach {key}."),
            )),
        },
    }
}

/// [`target`]'s word for "ask the user": [`Hub::team_call`] then puts a card in the chat; it is
/// never a caller's refusal.
const ASK: &str = "reach_ask";

fn number(key: &str) -> u64 {
    crate::store::number_of(key).unwrap_or(u64::MAX)
}

/// Whether a chat runs without permission questions: automatic approval on, or a mode that acts
/// without asking (v2's `automatic`).
fn automatic(e: &Entry) -> bool {
    e.chat.auto_approve
        || e.chat.options.iter().any(|o| {
            o["current"]
                .as_str()
                .is_some_and(|v| crate::options::is_automatic(o, v))
        })
}

/// What the reach rules read of a chat: its folder as the system has it when that was read.
fn view(e: &Entry) -> reach::Chat<'_> {
    reach::Chat {
        key: e.chat.key.as_str(),
        folder: e.session.real_folder.as_deref().unwrap_or(&e.chat.folder),
        team: e.chat.team,
        started_by: starter(e),
        project: e.session.work_project.as_deref(),
    }
}

/// A chat's folder as the system has it (a link, /tmp on macOS), so the same folder written two
/// ways is one work, as `chats.list`'s `projectPath` says it ([`crate::places::real`]). Read from
/// the disk, so never with the chats' lock held: once, when the chat is made or loaded
/// (`Session::real_folder`).
pub(super) fn real_folder(folder: &str) -> String {
    crate::places::real(Path::new(folder))
        .to_string_lossy()
        .into_owned()
}

/// `seen`: the user's reach setting and what the user said on cards ([`ask`]).
/// `args`: v2's `chats.list` filters, `window` (a key's part before its `:`) and `state`.
fn list(
    chats: &BTreeMap<String, Entry>,
    me: &str,
    seen: &ask::Seen,
    args: &Map<String, Value>,
) -> Value {
    let given = |k: &str| {
        args.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    let (window, state) = (given("window"), given("state"));
    // The team's chats as they were (closed ones among them), and every other open chat of this
    // computer, each saying whether the caller may reach it (crate::reach).
    let mut rows: Vec<&Entry> = chats
        .values()
        .filter(|e| e.chat.team || !e.chat.closed)
        .filter(|e| window.is_none_or(|w| e.chat.key.split(':').next() == Some(w)))
        .filter(|e| state.is_none_or(|s| e.chat.state == s))
        .collect();
    rows.sort_by_key(|e| number(&e.chat.key));
    let views: Vec<reach::Chat> = chats.values().map(view).collect();
    let mine = chats.get(me).map(view);
    let rows: Vec<Value> = rows
        .into_iter()
        .map(|e| {
            let c = &e.chat;
            // Of a chat outside the team, nothing of what was written in it: its name, folder,
            // account, state and marks only.
            let mut row = json!({"chat": c.key, "nickname": c.nickname, "state": c.state,
                "account": c.account, "folder": c.folder, "closed": c.closed, "you": c.key == me,
                "starred": c.starred, "important": c.important, "team": c.team});
            if c.team {
                row["options"] = json!(c.options);
            }
            // Who started it: a team chat's agent, or an MCP client outside Faustian (by name).
            if let Some(by) = &c.started_by {
                row["startedBy"] = by.clone();
            }
            if let Some(mine) = &mine {
                let to = view(e);
                row["canMessage"] = can_message(seen, &views, mine, &to);
                if seen.same.free
                    && let Some(why) = reach::same_work(&views, mine, &to)
                {
                    row["sameWork"] = json!(why);
                }
            }
            row
        })
        .collect();
    json!({"chats": rows})
}

/// `canMessage` for `from` reaching `to` ([`reach::can_message`]), with the pairs the user let
/// through on a card (for an hour or for good) `true`.
fn can_message(
    seen: &ask::Seen,
    views: &[reach::Chat],
    from: &reach::Chat,
    to: &reach::Chat,
) -> Value {
    let open = seen
        .open
        .contains(&crate::reach_file::pair(from.key, to.key));
    match reach::can_message(seen.setting, seen.same.free, views, from, to) {
        Value::Bool(false) | Value::String(_) if open => json!(true),
        can => can,
    }
}

/// Each open chat's peers (its `chats.list` row's `peers`, the app's "Konuşabilir: N ajan"): the
/// other open chats its agent may write to (`list_chats`' `canMessage` `true`, or `"ask"`: the
/// user is asked first), each by its nickname, in the list's order; a closed chat has none. Only
/// nicknames: no key, folder or account. Made again only when what the rules read changed since
/// the last time (`last`, a hash of it), so the daemon's tick ([`Hub::publish_list`]) costs
/// nothing while nothing changes.
pub(super) fn set_peers(
    chats: &mut BTreeMap<String, Entry>,
    seen: &ask::Seen,
    last: &mut Option<u64>,
) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    seen.setting.word().hash(&mut h);
    seen.same.free.hash(&mut h);
    seen.open.hash(&mut h);
    for e in chats.values() {
        let v = view(e);
        (v.key, v.folder, v.team, v.started_by, v.project).hash(&mut h);
        (&e.chat.nickname, e.chat.closed).hash(&mut h);
    }
    let now = h.finish();
    if *last == Some(now) {
        return;
    }
    *last = Some(now);
    let views: Vec<reach::Chat> = chats.values().map(view).collect();
    let mut keys: Vec<&String> = chats.keys().collect();
    keys.sort_by_key(|k| number(k));
    let open: Vec<&String> = keys
        .into_iter()
        .filter(|k| !chats[*k].chat.closed)
        .collect();
    let mut peers: BTreeMap<String, Vec<(String, bool)>> = BTreeMap::new();
    for me in &open {
        let mine = view(&chats[*me]);
        let names = open
            .iter()
            .filter_map(|to| {
                let ask = match can_message(seen, &views, &mine, &view(&chats[*to])) {
                    Value::Bool(true) => false,
                    Value::String(_) => true,
                    _ => return None,
                };
                Some((chats[*to].chat.nickname.clone(), ask))
            })
            .collect();
        peers.insert((*me).clone(), names);
    }
    for (key, e) in chats.iter_mut() {
        e.chat.peers = peers.remove(key).unwrap_or_default();
    }
}

/// An item as `team.read` gives it; none for what it leaves out.
fn read_item(i: &Value) -> Option<Value> {
    let text = i["text"].as_str().unwrap_or("");
    match i["kind"].as_str()? {
        "user" => {
            let mut v = json!({"kind": "user", "text": text});
            if let Some(from) = i["label"].as_str() {
                v["from"] = json!(from);
            }
            Some(v)
        }
        "agent" => Some(json!({"kind": "agent", "text": text})),
        "tool" => Some(json!({"kind": "tool", "title": i["title"].as_str().unwrap_or("")})),
        _ => None,
    }
}

fn read(
    chats: &BTreeMap<String, Entry>,
    me: &str,
    seen: &ask::Seen,
    args: &Map<String, Value>,
) -> Result<Value, Notice> {
    let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
    let e = target(chats, me, seen, name)?;
    Ok(page(e, args, false))
}

/// A page of `e` as `team.read` and the hub's own `chat.read` give it (v2's `chat.read`
/// arguments: `before`, `limit`, `maxChars`); with `question`, the question its agent waits on
/// ([`open_question`]): for the user's own clients and an outside client with the permissions
/// grant, never another agent.
pub(super) fn page(e: &Entry, args: &Map<String, Value>, question: bool) -> Value {
    let number = |k: &str| {
        args.get(k)
            .and_then(Value::as_u64)
            .map(|n| usize::try_from(n).unwrap_or(usize::MAX))
    };
    let total = e.chat.items.len();
    let end = number("before").map_or(total, |b| b.min(total));
    let limit = number("limit")
        .unwrap_or(limits::READ_DEFAULT)
        .clamp(1, limits::READ_LIMIT);
    let max = number("maxChars")
        .unwrap_or(limits::READ_ITEM_CHARS)
        .clamp(limits::READ_ITEM_MIN, limits::READ_ITEM_MAX);
    let start = end.saturating_sub(limit);
    // From the newest back, within the characters allowed in all: the first left out is where
    // the page before begins.
    let mut first = start;
    let mut left = limits::READ_CHARS;
    let mut items = Vec::new();
    for (at, i) in e.chat.items[start..end].iter().enumerate().rev() {
        let at = start + at;
        let Some(mut item) = read_item(i) else {
            continue;
        };
        let (field, most) = if item["kind"] == "tool" {
            ("title", max.min(limits::READ_TITLE_CHARS))
        } else {
            ("text", max)
        };
        let text = cut(item[field].as_str().unwrap_or(""), most);
        let n = text.chars().count();
        if n > left && !items.is_empty() {
            first = at + 1;
            break;
        }
        left = left.saturating_sub(n);
        item[field] = json!(text);
        item["at"] = json!(at);
        items.push(item);
    }
    items.reverse();
    let next = (first > 0).then_some(first);
    let mut out = json!({"chat": e.chat.key, "nickname": e.chat.nickname, "state": e.chat.state,
        "items": items, "total": total, "nextBefore": next, "more": next.is_some()});
    if let Some(p) = open_question(e, max).filter(|_| question) {
        out["permission"] = p;
    }
    out
}

/// The agent's permission question `e` waits on (its latest open one) as v2's page gives it:
/// `{id, title, detail, toolKind?, options: [{id, label, kind}]}`, the detail cut at `max`;
/// `id` is what `answer_permission` takes. A card of the hub's own is the user's, not here.
fn open_question(e: &Entry, max: usize) -> Option<Value> {
    let (id, &(_, n)) = e.session.perms.iter().max_by_key(|(_, (_, n))| *n)?;
    let p = e.chat.items.get(n)?;
    let options: Vec<Value> = p["options"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| json!({"id": o["id"], "label": o["name"], "kind": o["kind"]}))
        .collect();
    let mut q = json!({"id": id, "title": p["title"].as_str().unwrap_or(""),
        "detail": cut(p["detail"].as_str().unwrap_or(""), max), "options": options});
    if let Some(k) = p["toolKind"].as_str() {
        q["toolKind"] = json!(k);
    }
    Some(q)
}

/// `text` cut at `max` characters as v2 cuts a page's text: its start, and how many more.
fn cut(text: &str, max: usize) -> String {
    let n = text.chars().count();
    if n <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}… [{} more characters]", n - max)
}

async fn write_line(w: &mut WriteHalf<BoxIo>, v: &Value) -> std::io::Result<()> {
    let mut line = v.to_string();
    line.push('\n');
    w.write_all(line.as_bytes()).await?;
    w.flush().await
}

/// Whether the agent takes an MCP server over HTTP (ACP
/// `agentCapabilities.mcpCapabilities.http`).
pub(super) fn takes_http(agent: &faustian_agent::Agent) -> bool {
    agent.init_result()["agentCapabilities"]["mcpCapabilities"]["http"] == true
}

/// The hub's HTTP MCP endpoint at `port` ([`crate::mcp::serve`]).
fn endpoint_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/mcp")
}

fn error_of(n: &Notice) -> Value {
    json!({"code": n.code, "args": n.args, "message": n.text})
}

impl Hub {
    /// Where the team socket listens: from now on agent chats get the tools.
    pub fn set_team_address(&self, address: Address) {
        let _ = self.team_address.set(address);
    }

    /// The port of the HTTP MCP endpoint the hub keeps, as [`crate::mcp::keep`] says it: given
    /// to the agents that take one (`http`, [`Hub::team_servers`]). When a new one comes at
    /// another port, the open chats whose agents were given the old one are told.
    pub fn set_mcp_port(self: &Arc<Self>, port: tokio::sync::watch::Receiver<Option<u16>>) {
        let mut seen = port.clone();
        if self.mcp_port.set(port).is_err() {
            return;
        }
        let me = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut had = *seen.borrow_and_update();
            while seen.changed().await.is_ok() {
                let now = *seen.borrow_and_update();
                if let (Some(old), Some(new)) = (had, now)
                    && old != new
                {
                    let Some(me) = me.upgrade() else { break };
                    me.mcp_moved(old);
                }
                if now.is_some() {
                    had = now;
                }
            }
        });
    }

    /// The endpoint at `old` is gone and a new one listens elsewhere: an agent given `old` no
    /// longer reaches the tools until its next session, and its open chat says so.
    fn mcp_moved(&self, old: u16) {
        let url = endpoint_url(old);
        (self.say)("mcp.serve.moved", json!({"from": old}));
        let notice = Notice::new(
            "team_mcp_moved",
            json!({}),
            "This agent lost its connection to Faustian's tools (list_chats, send_message and \
             the others): their address changed. It has them again from its next session.",
        );
        let mut chats = self.chats.lock().unwrap();
        for e in chats.values_mut().filter(|e| {
            !e.chat.closed && e.session.mcp_given.iter().any(|s| s["url"] == url.as_str())
        }) {
            e.chat.notice(&notice);
        }
        drop(chats);
        self.poke();
    }

    /// An agent chat's MCP servers for the session it opens now (with a new token, which
    /// replaces any earlier one): every chat's, on the team or not, as in v2 (whom it reaches is
    /// [`crate::reach`]'s); none when the team socket is not there. An agent that takes an MCP
    /// server over HTTP (`http`, [`takes_http`]) gets the hub's endpoint with its token in its
    /// own `Authorization` header, while there is one; any other, a `faustiand mcp` of its own
    /// with the token in its environment.
    pub(super) fn team_servers(&self, key: &str, http: bool) -> Vec<Value> {
        let there = self.with_chat(key, |e| e.session.team_token = None);
        let Some(address) = self.team_address.get().filter(|_| there.is_some()) else {
            return Vec::new();
        };
        let Ok(token) = faustian_link::auth::new_nonce() else {
            return Vec::new();
        };
        let port = self
            .mcp_port
            .get()
            .filter(|_| http)
            .and_then(|p| *p.borrow());
        if let Some(port) = port {
            self.with_chat(key, |e| e.session.team_token = Some(token.clone()));
            return vec![json!({
                "type": "http",
                "name": "faustian",
                "url": endpoint_url(port),
                "headers": [{"name": "Authorization", "value": format!("Bearer {token}")}],
            })];
        }
        let Ok(exe) = std::env::current_exe() else {
            return Vec::new();
        };
        self.with_chat(key, |e| e.session.team_token = Some(token.clone()));
        vec![json!({
            "name": "faustian",
            "command": exe.to_string_lossy(),
            "args": ["mcp"],
            "env": [
                {"name": team::TOKEN_ENV, "value": token},
                {"name": team::ADDRESS_ENV, "value": team::address_text(address)},
            ],
        })]
    }

    /// Accepts team connections until the hub ends.
    pub async fn serve_team(self: Arc<Self>, mut listener: Listener) {
        loop {
            match listener.accept().await {
                Ok(io) => {
                    let me = self.clone();
                    tokio::spawn(async move { me.team_conn(io).await });
                }
                // Out of handles, say: not a busy loop.
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    }

    async fn team_conn(self: Arc<Self>, io: BoxIo) {
        let (r, mut w) = tokio::io::split(io);
        let mut r = BufReader::new(r);
        let Ok(Some(first)) = team::read_line(&mut r, LINE_MAX).await else {
            return;
        };
        let token = serde_json::from_str::<Value>(&first)
            .ok()
            .and_then(|v| v["token"].as_str().map(str::to_string))
            .unwrap_or_default();
        let client = match self.who(&token) {
            None => {
                let _ = write_line(&mut w, &json!({"error": error_of(&team_off())})).await;
                return;
            }
            Some(Caller::Client(c)) => Some(c.id),
            Some(Caller::Chat(_)) => None,
        };
        // An outside client's connection is counted while open, and ends at once when the
        // user removes it: told so first, so its next call is answered "not connected". Counted
        // before its "ok": a list asked for once the client has it shows it.
        let _online = client.as_deref().map(|id| self.clients.joined(id));
        if write_line(&mut w, &json!({"ok": true})).await.is_err() {
            return;
        }
        let mut removals = self.clients.removals();
        loop {
            let line = tokio::select! {
                line = team::read_line(&mut r, LINE_MAX) => line,
                Ok(()) = removals.changed(), if client.is_some() => {
                    if self.clients.knows(&token) {
                        continue;
                    }
                    let _ = write_line(&mut w, &json!({"error": error_of(&team_off())})).await;
                    return;
                }
            };
            let Ok(Some(line)) = line else {
                break;
            };
            let Ok(m) = serde_json::from_str::<Value>(&line) else {
                break;
            };
            let args = m["args"].as_object().cloned().unwrap_or_default();
            let called = self.team_call(&token, m["op"].as_str().unwrap_or(""), &args);
            // A team call may change the list (a chat started) as a call to the hub does.
            self.poke();
            let result = match called {
                // A card is answered, or runs out, whether or not its caller stays.
                Ok(Answer::Later(f)) => {
                    let card = tokio::spawn(f);
                    unless_gone(&mut r, async {
                        card.await.unwrap_or_else(|_| Err(team_off()))
                    })
                    .await
                }
                // A wait whose caller hung up ends with it: nothing waits for that answer
                // any more (it may be waited for again, or comes as a message).
                called => unless_gone(&mut r, ask::settle(called)).await,
            };
            let Some(result) = result else {
                break;
            };
            let answer = match result {
                Ok(result) => json!({"id": m["id"], "result": result}),
                Err(n) => json!({"id": m["id"], "error": error_of(&n)}),
            };
            if write_line(&mut w, &answer).await.is_err() {
                break;
            }
        }
    }

    /// `team.list` for `me`: the folders are read off the lock, then the rows made under it (a
    /// chat that came meanwhile is compared by its folder as written).
    fn team_list(&self, me: &str, args: &Map<String, Value>) -> Value {
        let seen = self.seen();
        list(&self.chats.lock().unwrap(), me, &seen, args)
    }

    /// A team op called with `token` (checked again at every call).
    fn team_call(
        self: &Arc<Self>,
        token: &str,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let caller = self.who(token).ok_or_else(team_off)?;
        // Only the user's, whoever's token this is ([`crate::mcp::user_only`]).
        if let Some((code, why)) = crate::mcp::user_only(op) {
            return Err(Notice::new(code, json!({"op": op}), why));
        }
        let me = match caller {
            Caller::Chat(key) => key,
            Caller::Client(c) => return self.client_call(&c, op, args),
        };
        // The token still opens its chat (the HTTP endpoint asks so at each request it answers
        // itself, `mcp::still_open`); nothing else, nothing said.
        if op == "team.check" {
            return Ok(Answer::Now(json!({})));
        }
        // What its `faustiand mcp` lists hangs on these switches of the user's (the ops'
        // `agentsIf`): a tool the user has not let agents use is not listed.
        if op == "team.whoami" {
            let may = self.reach.lock().unwrap().saved.may_create_projects;
            // v2's defaults where v3 has no switch yet: the agent browser on
            // (faustian.browser.agents, n7aczp), running jobs off (agentsMayRun, ffpya0).
            return Ok(Answer::Now(
                json!({"role": "chat", "mayCreateProjects": may,
                "mayBrowse": true, "mayRunJobs": false}),
            ));
        }
        // What a chat's token may do: v2's table ([`crate::mcp::agent_may`]), here as there.
        if let Some(row) = crate::mcp::table_op(op)
            && let Some(why) = crate::mcp::agent_refusal(row)
        {
            return Err(Notice::new(
                "team_not_allowed",
                json!({"op": row.name, "grant": row.grant}),
                why,
            ));
        }
        // The arguments as the op's tool and the op table have them, as v2's hub checked them.
        if let Some(why) = crate::mcp::bad_args(op, args) {
            return Err(Notice::new("team_bad_args", json!({"op": op}), why));
        }
        let to = args.get("chat").and_then(Value::as_str).unwrap_or("");
        (self.say)("team.call", json!({"op": op, "from": me, "to": to}));
        let called = match op {
            "team.list" => Ok(Answer::Now(self.team_list(&me, args))),
            "team.read" => {
                let seen = self.seen();
                read(&self.chats.lock().unwrap(), &me, &seen, args).map(Answer::Now)
            }
            "team.send" => self.team_send(&me, args),
            "team.start" => self.team_start(&me, args),
            "team.wait" => self.team_wait(&me, args),
            "team.stopTurn" => self.team_stop_turn(&me, args),
            "team.flag" => self.team_flag(&me, args),
            "team.accounts" => Ok(self.team_accounts()),
            "team.projects" => Ok(self.team_projects(&me)),
            "team.option" => self.team_option(&me, args),
            "team.createProject" => self.team_create_project(&me, args),
            "team.createItems" => self.team_items(&me, "items.create", args),
            "team.updateItems" => self.team_items(&me, "items.update", args),
            "team.limits" => self.team_limits(args),
            "team.setLimit" => self.team_set_limit(&me, args),
            _ if crate::mcp::not_yet_notice(op).is_some() => Err(not_yet(op)),
            _ => Err(Notice::new(
                "team_unknown_op",
                json!({"op": op}),
                format!("The team has no op {op:?}."),
            )),
        };
        // A chat the user is to be asked about: a card in it, and the op runs again once the
        // user lets it (nothing was done before the check).
        match called {
            Err(n) if n.code == ASK => {
                let to = n.args["chat"].as_str().unwrap_or("").to_string();
                self.ask_user(token, &me, op, args, &to)
            }
            r => r,
        }
    }
}

/// Who calls with a token: a chat's agent (the chat's key) or an MCP client outside Faustian
/// ([`crate::mcp::clients`]). A chat's token wins, as in v2.
enum Caller {
    Chat(String),
    Client(crate::mcp::clients::Client),
}

impl Hub {
    fn who(&self, token: &str) -> Option<Caller> {
        if let Some(key) = caller(&self.chats.lock().unwrap(), token) {
            return Some(Caller::Chat(key));
        }
        self.clients
            .who(token, crate::mcp::clients::now_ms())
            .map(Caller::Client)
    }

    /// The name a caller's messages and stops go by: its chat's nickname, or an outside
    /// client's name with "(MCP)" (v2's label).
    fn caller_name(&self, chats: &BTreeMap<String, Entry>, me: &str) -> Option<String> {
        match me.strip_prefix("client:") {
            Some(id) => self.clients.name_of(id).map(|n| format!("{n} (MCP)")),
            None => chats.get(me).map(|e| e.chat.nickname.clone()),
        }
    }

    /// A team op called by an outside client `c`: its grants as v2's hub checked them, and no
    /// reach rule (v2 had none for clients).
    fn client_call(
        self: &Arc<Self>,
        c: &crate::mcp::clients::Client,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        match op {
            "team.check" => return Ok(Answer::Now(json!({}))),
            // What its `faustiand mcp` lists: the tools of its grants.
            "team.whoami" => {
                return Ok(Answer::Now(json!({"role": "client", "grants": c.grants})));
            }
            _ => {}
        }
        let Some(row) = crate::mcp::table_op(op) else {
            return Err(Notice::new(
                "team_unknown_op",
                json!({"op": op}),
                format!("The team has no op {op:?}."),
            ));
        };
        if let Some(why) = c.refusal(row.name, row.grant) {
            return Err(Notice::new(
                "team_not_allowed",
                json!({"op": row.name, "grant": row.grant}),
                why,
            ));
        }
        if let Some(why) = crate::mcp::bad_args(op, args) {
            return Err(Notice::new("team_bad_args", json!({"op": op}), why));
        }
        let to = args.get("chat").and_then(Value::as_str).unwrap_or("");
        (self.say)("team.call", json!({"op": op, "client": c.id, "to": to}));
        let me = client_key(&c.id);
        // A chat that runs without permission questions is for those with autoChats only (v2):
        // a message or a setting from another could make it do anything.
        if matches!(op, "team.send" | "team.option") && !c.grants.contains(&"autoChats") {
            let chats = self.chats.lock().unwrap();
            if let Ok(e) = find(&chats, to)
                && automatic(e)
            {
                let does = if op == "team.send" {
                    "messaging it"
                } else {
                    "changing it"
                };
                return Err(Notice::new(
                    "team_automatic_chat",
                    json!({"chat": e.chat.key}),
                    format!(
                        "{} runs without permission questions (automatic approval or an automatic \
                         mode); {does} needs the autoChats grant.",
                        e.chat.nickname
                    ),
                ));
            }
        }
        match op {
            "team.send" => return self.team_send(&me, args),
            "team.wait" => return self.team_wait(&me, args),
            "team.stopTurn" => return self.team_stop_turn(&me, args),
            "team.flag" => return self.team_flag(&me, args),
            "team.option" => return self.team_option(&me, args),
            "team.start" => return self.client_start(c, args),
            "team.permission" => return self.client_permission(c, args),
            "team.accounts" => return Ok(self.team_accounts()),
            "team.projects" => return Ok(self.team_projects(&me)),
            "team.limits" => return self.team_limits(args),
            // The MCP servers (98k3ly): read as the app reads them, each change an owner card.
            "team.mcpServers" => {
                let view = self.mcp_servers_view(args);
                return Ok(Answer::Later(Box::pin(
                    async move { Ok(viewed(view.await)) },
                )));
            }
            "team.chatMcp" => {
                let view = self.chat_mcp_view(args).map_err(|e| {
                    Notice::new("team_unknown_chat", json!({"chat": to}), e.message)
                })?;
                return Ok(Answer::Later(Box::pin(
                    async move { Ok(viewed(view.await)) },
                )));
            }
            "team.mcpAdd" | "team.mcpEdit" | "team.mcpSet" | "team.mcpRemove"
            | "team.chatMcpSet" => return self.client_asks(c, row.name, args),
            _ => {}
        }
        let seen = self.seen();
        let chats = self.chats.lock().unwrap();
        match op {
            "team.list" => {
                // No chat of its own: no `you`, and every chat is one it may read (v2).
                let mut all = list(&chats, "", &seen, args);
                for row in all["chats"].as_array_mut().into_iter().flatten() {
                    if let Some(o) = row.as_object_mut() {
                        o.remove("you");
                    }
                }
                Ok(Answer::Now(all))
            }
            "team.read" => {
                let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
                let question = c.grants.contains(&"permissions");
                find(&chats, name).map(|e| Answer::Now(page(e, args, question)))
            }
            _ if crate::mcp::not_yet_notice(op).is_some() => Err(not_yet(op)),
            _ => Err(Notice::new(
                "team_unknown_op",
                json!({"op": op}),
                format!("The team has no op {op:?} for MCP clients."),
            )),
        }
    }
}

/// What a read done off the hub's threads gave: its answer, or an empty one when it broke.
fn viewed(done: Result<Value, tokio::task::JoinError>) -> Value {
    done.unwrap_or_else(|_| json!({}))
}

/// How long a call waits for its answer (`wait`, `timeoutSeconds`); none when it does not.
fn wait_of(args: &Map<String, Value>) -> Option<u64> {
    (args.get("wait").and_then(Value::as_bool) == Some(true)).then(|| {
        args.get("timeoutSeconds")
            .and_then(Value::as_u64)
            .unwrap_or(limits::WAIT_DEFAULT)
            .clamp(1, limits::WAIT_MAX)
    })
}

/// A waiting `send_message`'s result: the answer, or after `seconds` what was sent (the answer
/// then comes as a message).
async fn waited(
    mut rx: oneshot::Receiver<Result<Value, Notice>>,
    seconds: u64,
    mut sent: Value,
) -> Result<Value, Notice> {
    match tokio::time::timeout(Duration::from_secs(seconds), &mut rx).await {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => Err(team_off()),
        Err(_) => {
            // Came just now: taken; else it comes as a message.
            if let Ok(r) = rx.try_recv() {
                return r;
            }
            sent["status"] = json!("waiting");
            sent["note"] = json!(format!(
                "No answer within {seconds} s; it comes to your chat as a new message when it is ready, or call wait_reply with this messageId."
            ));
            Ok(sent)
        }
    }
}

/// `f`'s result, or none when the connection's caller hung up first (its input ended). A next
/// line that comes meanwhile means it is there: `f` is then waited out.
async fn unless_gone<R, T>(r: &mut R, f: impl std::future::Future<Output = T>) -> Option<T>
where
    R: tokio::io::AsyncBufRead + Unpin,
{
    use tokio::io::AsyncBufReadExt;
    let mut f = std::pin::pin!(f);
    tokio::select! {
        v = &mut f => return Some(v),
        read = r.fill_buf() => {
            if !matches!(read, Ok(b) if !b.is_empty()) {
                return None;
            }
        }
    }
    Some(f.await)
}

/// A start past the deepest chain refused (`asked`: the user said no, or did not answer).
fn too_deep(asked: bool) -> Notice {
    let max = limits::DEPTH;
    let also = if asked {
        ", and the user did not allow more"
    } else {
        ""
    };
    Notice::new(
        "team_depth",
        json!({"max": max}),
        format!("A chain of agents starting agents is at most {max} deep{also}."),
    )
}

impl Hub {
    /// `team.start` from `me` past the deepest chain (`depth`): a card in `me` asks the user
    /// (v2's `mcpMoreNested`); allowed, `me`'s agent may start agents deeper from now on, and
    /// the start runs again from the start, every check made again.
    fn ask_deeper(
        self: &Arc<Self>,
        me: &str,
        args: &Map<String, Value>,
        depth: u32,
    ) -> Result<Answer, Notice> {
        let most = u64::from(limits::DEPTH);
        let Some((rx, id)) = self.open_card(me, "nested", u64::from(depth), most)? else {
            return Err(too_deep(true));
        };
        (self.say)("team.nested_ask", json!({"chat": me, "depth": depth}));
        let hub = self.clone();
        let (me, args) = (me.to_string(), args.clone());
        Ok(Answer::Later(Box::pin(async move {
            let allow = hub.card_answer(&id, rx).await;
            (hub.say)(
                "team.nested",
                json!({"chat": me, "depth": depth, "allowed": allow}),
            );
            if !allow {
                return Err(too_deep(true));
            }
            hub.with_chat(&me, |e| e.session.deeper_ok = true);
            ask::settle(hub.team_start(&me, &args)).await
        })))
    }

    /// `team.send` from `me`.
    fn team_send(self: &Arc<Self>, me: &str, args: &Map<String, Value>) -> Result<Answer, Notice> {
        let text = args.get("text").and_then(Value::as_str).unwrap_or("");
        check_text(text)?;
        let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
        let wait = wait_of(args);
        let seen = self.seen();
        let mut chats = self.chats.lock().unwrap();
        let target = target(&chats, me, &seen, name)?;
        let to = target.chat.key.clone();
        // On the caller's work, with the same work free: the loop guard only (v2's
        // `sameWorkCharge`).
        let same = seen.same.free && {
            let views: Vec<reach::Chat> = chats.values().map(view).collect();
            chats
                .get(me)
                .is_some_and(|m| reach::same_work(&views, &view(m), &view(target)).is_some())
        };
        if to == me {
            return Err(Notice::new(
                "team_own_chat",
                json!({}),
                "That is your own chat; answer in your reply instead.",
            ));
        }
        if target.chat.closed {
            return Err(closed(&to));
        }
        let st = self.team.lock().unwrap();
        if wait.is_some() && st.waits_for(&to, me) {
            return Err(Notice::new(
                "team_circle",
                json!({"chat": to}),
                format!("{to} is waiting for your answer; answer in your reply instead."),
            ));
        }
        // An outside client's message starts no chain and has no chat to count it in (v2: no
        // hop counter and no caps for a client; the user's own grants are its limit).
        if is_client(me) {
            drop(st);
            drop(chats);
            return self.deliver(me, &to, text, 0, wait);
        }
        let from = chats.get_mut(me).ok_or_else(team_off)?;
        if same {
            count_same(&mut from.session.same_sent, seen.same.hourly)?;
            let hops = from.session.turn_hops;
            drop(st);
            drop(chats);
            return self.deliver(me, &to, text, hops, wait);
        }
        let hops = from.session.turn_hops + 1;
        if hops > limits::hops() {
            return Err(chain_stopped(from));
        }
        let max = seen.caps.waiting;
        if st.pending.values().filter(|p| p.from == me).count() >= max {
            return Err(Notice::new(
                "team_pending",
                json!({"max": max}),
                format!("{max} of your messages wait for their answers already."),
            ));
        }
        count_sent(from)?;
        drop(st);
        drop(chats);
        self.deliver(me, &to, text, hops, wait)
    }

    /// `team.start` from `me`: a new chat its agent started (on the team when `me` is), its first
    /// message `me`'s.
    fn team_start(self: &Arc<Self>, me: &str, args: &Map<String, Value>) -> Result<Answer, Notice> {
        // The user's switch (Settings > "Ajanlar ajan başlatabilsin", reach.json's mayStart):
        // read alone, before the chats lock.
        if !self.reach.lock().unwrap().saved.may_start {
            return Err(Notice::new(
                "team_start_off",
                json!({}),
                "The user has set Faustian not to let agents start agents (Settings › Agents and accounts). Do the work in this chat, or ask the user to turn it on.",
            ));
        }
        let text = first_message(args)?;
        let asked = args.get("folder").and_then(Value::as_str).unwrap_or("");
        let rules = self.seen();
        let same_rules = rules.same;
        let (account, base, name, depth, hops, team, known, real_base, project, deeper) = {
            let chats = self.chats.lock().unwrap();
            let e = chats.get(me).ok_or_else(team_off)?;
            if let Some(by) = starter(e)
                && chats.get(by).is_none_or(|s| s.chat.closed)
            {
                return Err(Notice::new(
                    "team_starter_closed",
                    json!({}),
                    "The chat that started yours is closed: yours starts no agents.",
                ));
            }
            let depth = e.chat.team_depth + 1;
            // Past the deepest chain: the user is asked (plan/18 `agents.nestedStart` "ask", v2's
            // question), once for the chat; with "no" it is refused.
            let deeper = depth > limits::DEPTH && !e.session.deeper_ok;
            if deeper && !rules.caps.nested_ask {
                return Err(too_deep(false));
            }
            let started = || {
                chats
                    .values()
                    .filter(|c| starter(c).is_some() && !c.chat.closed)
            };
            if started().filter(|c| starter(c) == Some(me)).count() >= limits::CHILDREN {
                let max = limits::CHILDREN;
                return Err(Notice::new(
                    "team_children",
                    json!({"max": max}),
                    format!("Your agent has {max} open chats it started already."),
                ));
            }
            let busy = limits::busy();
            if started().count() >= busy {
                return Err(Notice::new(
                    "team_busy",
                    json!({"max": busy}),
                    format!("{busy} chats agents started are open already."),
                ));
            }
            let e = chats.get(me).expect("found above");
            // The chain's count is checked once the folder says whether the start is on the
            // caller's work (then it is not: v2's same-work start).
            let hops = e.session.turn_hops;
            let real_base = e.session.real_folder.clone();
            let project = e.session.work_project.clone();
            let c = &e.chat;
            let (account, base, name, team) = (
                c.account.clone(),
                c.folder.clone(),
                c.nickname.clone(),
                c.team,
            );
            let known: std::collections::BTreeSet<String> =
                chats.values().map(|e| e.chat.folder.clone()).collect();
            let known: Vec<String> = known.into_iter().collect();
            (
                account, base, name, depth, hops, team, known, real_base, project, deeper,
            )
        };
        let never = Never::new(crate::places::home().as_deref(), &self.root);
        let folder = inside(&base, asked, &known, &never)?;
        if deeper {
            return self.ask_deeper(me, args, depth);
        }
        // In its own folder (or one inside it) or its item's project: on its work, free but for
        // the loop guards (v2's `sameWorkFolder` or `workFolders`, with `mcp.sameWorkFree` on).
        let same = same_rules.free
            && (reach::same_folder(real_base.as_deref().unwrap_or(&base), &folder)
                || project
                    .as_deref()
                    .is_some_and(|p| Path::new(&folder).starts_with(p)));
        let hops = {
            let mut chats = self.chats.lock().unwrap();
            // The work the start goes into (its item's project when the folder is in it, else
            // the folder's tree): past `agents.groupRunning` of its agents at work, refused, as
            // v2's `groupHold`.
            let in_project = project
                .as_deref()
                .filter(|p| Path::new(&folder).starts_with(p));
            let busy = chats
                .values()
                .filter(|c| !c.chat.closed)
                .filter(|c| matches!(c.chat.state.as_str(), "running" | "permission" | "starting"))
                .map(view)
                .filter(|v| {
                    in_project.is_some_and(|p| v.project == Some(p))
                        || reach::same_folder(v.folder, &folder)
                })
                .count();
            let most = rules.caps.group_running;
            if busy >= most {
                return Err(Notice::new(
                    "team_group_running",
                    json!({"max": most}),
                    format!(
                        "{most} agents are already busy on this work; start more once some finish."
                    ),
                ));
            }
            let e = chats.get_mut(me).ok_or_else(team_off)?;
            if same {
                count_same_start(&mut e.session.same_starts, same_rules.starts)?;
                hops
            } else if hops + 1 > limits::hops() {
                return Err(chain_stopped(e));
            } else {
                hops + 1
            }
        };
        let account = match args.get("account").and_then(Value::as_str).map(str::trim) {
            Some(asked) if !asked.is_empty() => self.account_to_start(&account, asked)?,
            _ => account,
        };
        // Only a start with a first message is a message, as v2 charged one: a start alone is
        // held by the starts' own limits (children, depth), not the rate.
        if text.is_some() {
            let mut chats = self.chats.lock().unwrap();
            let e = chats.get_mut(me).ok_or_else(team_off)?;
            if same {
                count_same(&mut e.session.same_sent, same_rules.hourly)?;
            } else {
                count_sent(e)?;
            }
        }
        let by = json!({"chat": me, "name": name});
        let given = |k: &str| {
            args.get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
        };
        // Set before its first message, as agent.start sets them: one its agent does not offer,
        // or a mode that acts without asking, is said in the new chat and not set.
        let start_with = ["model", "effort", "mode"]
            .into_iter()
            .filter_map(|k| given(k).map(|v| (k, v.to_string())))
            .collect();
        let (key, nickname, _) = self
            .new_chat(
                &account,
                &folder,
                false,
                given("nickname"),
                None,
                Default::default(),
                start_with,
                |c| {
                    // On the team only when its starter is: a chat outside it does not bring
                    // one onto the team's work by starting it (it is on its starter's anyway).
                    c.team = team;
                    c.started_by = Some(by);
                    c.team_depth = depth;
                },
            )
            .map_err(start_failed)?;
        self.with_chat(&key, |e| {
            e.chat.notice(&Notice::new(
                "started_by",
                json!({"name": name, "chat": me}),
                format!("{name} started this chat: an agent of the team, with its account, in its folder."),
            ));
        });
        match text {
            Some(text) => self.deliver(me, &key, text, hops, wait_of(args)),
            None => Ok(Answer::Now(json!({"chat": key, "nickname": nickname}))),
        }
    }

    /// `team.permission` from the outside client `c` (its permissions grant checked): an agent's
    /// open permission question answered "allow once" or "reject once", as v2 let a client (an
    /// "always" would change what the agent may do from now on: the user's choice only). A card
    /// that asks the user whether an agent may reach a chat is the user's to answer, in the app:
    /// not one a client answers. The card says who decided it ("Name (MCP)").
    fn client_permission(
        &self,
        c: &crate::mcp::clients::Client,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let s = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("");
        let (item, option) = (s("item"), s("option"));
        let mut chats = self.chats.lock().unwrap();
        let key = find(&chats, s("chat"))?.chat.key.clone();
        let e = chats.get_mut(&key).expect("found above");
        let Some(&(_, n)) = e.session.perms.get(item) else {
            return Err(Notice::new(
                "team_no_question",
                json!({"chat": key, "item": item}),
                format!(
                    "There is no open permission question {item:?} in {} (read_chat gives them).",
                    e.chat.nickname
                ),
            ));
        };
        let Some(kind) = e.chat.items[n]["options"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|o| o["id"] == option)
            .and_then(|o| o["kind"].as_str())
            .map(str::to_string)
        else {
            return Err(Notice::new(
                "team_no_option",
                json!({"item": item, "option": option}),
                format!("The question {item:?} has no option {option:?}."),
            ));
        };
        if !matches!(kind.as_str(), "allow_once" | "reject_once") {
            return Err(Notice::new(
                "team_option_once",
                json!({"option": option, "kind": kind}),
                "Only \"allow once\" and \"reject\" can be chosen through MCP; \"always\" is the user's choice in Faustian.",
            ));
        }
        let by = format!("{} (MCP)", c.name);
        super::decide_permission(e, item, option, &kind, &by);
        drop(chats);
        (self.say)(
            "team.permission",
            json!({"client": c.id, "chat": key, "kind": kind}),
        );
        Ok(Answer::Now(
            json!({"chat": key, "decision": kind, "decidedBy": by}),
        ))
    }

    /// `team.start` from the outside client `c` (its start grant checked): a new chat with the
    /// account and in the folder it names, as v2 had it. Neither is taken from a chat, so both
    /// are needed; the folder is any the user's computer has but Faustian's own data, the
    /// account any of the user's (no group: a client has none). The chat is no agent's child:
    /// the user's own, its first message the client's, its head saying who started it.
    fn client_start(
        self: &Arc<Self>,
        c: &crate::mcp::clients::Client,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let me = client_key(&c.id);
        let text = first_message(args)?;
        let given = |k: &str| {
            args.get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
        };
        let asked = given("folder").unwrap_or("");
        check_folder(Path::new(asked))?;
        let real = std::fs::canonicalize(asked).map_err(|e| {
            Notice::new(
                "team_start_failed",
                json!({"error": e.to_string()}),
                format!("The chat could not start: {e}"),
            )
        })?;
        let never = Never::new(crate::places::home().as_deref(), &self.root);
        if never.data(&real) {
            return Err(Notice::new(
                "team_folder_outside",
                json!({"folder": asked}),
                format!(
                    "\"{asked}\" is Faustian's own data (the accounts' sign-ins are there): no \
                     agent starts there."
                ),
            ));
        }
        let Some(wanted) = given("account") else {
            return Err(Notice::new(
                "team_no_account",
                json!({"account": ""}),
                "Name the account the new agent starts with (list_accounts gives them).",
            ));
        };
        let rows = self.accounts();
        let row = account_named(&rows, wanted)?;
        let account = row["id"].as_str().unwrap_or(wanted).to_string();
        let shown = format!(
            "{} · {}",
            row["toolName"].as_str().unwrap_or(""),
            row["label"].as_str().unwrap_or("")
        );
        let start_with = ["model", "effort", "mode"]
            .into_iter()
            .filter_map(|k| given(k).map(|v| (k, v.to_string())))
            .collect();
        let name = format!("{} (MCP)", c.name);
        let (key, nickname, _) = self
            .new_chat(
                &account,
                &plain(real),
                false,
                given("nickname"),
                None,
                Default::default(),
                start_with,
                // Its starter by name, with no chat (v2: an outside agent's start has its name
                // and no key).
                |chat| chat.started_by = Some(json!({"name": name})),
            )
            .map_err(start_failed)?;
        self.with_chat(&key, |e| {
            e.chat.notice(&Notice::new(
                "started_by_client",
                json!({"name": name, "account": shown}),
                format!("{name} started this chat with {shown}: an MCP client outside Faustian."),
            ));
        });
        match text {
            Some(text) => self.deliver(&me, &key, text, 0, wait_of(args)),
            None => Ok(Answer::Now(json!({"chat": key, "nickname": nickname}))),
        }
    }

    /// The account `asked` (its id, its name, or "<tool> · <name>", any case), as an agent of
    /// account `mine` may start one with: only of its own group, as v2's account groups have it
    /// (`accountgroups.js`: a group's name compared without case or outer spaces; accounts with
    /// no group are a group of their own; the groups read now, from the cards). The refusal says
    /// both groups and the accounts it may use, in v2's words.
    fn account_to_start(&self, mine: &str, asked: &str) -> Result<String, Notice> {
        let rows = self.accounts();
        let account = account_named(&rows, asked)?;
        let group = |r: &Value| r["group"].as_str().unwrap_or("").to_string();
        let own = rows
            .iter()
            .find(|r| r["id"] == mine)
            .map(group)
            .unwrap_or_default();
        let theirs = group(account);
        let key = crate::accounts::group_key;
        let id = account["id"].as_str().unwrap_or(asked).to_string();
        if key(&own) == key(&theirs) {
            return Ok(id);
        }
        let said = |g: &str| {
            if g.is_empty() {
                "no group".to_string()
            } else {
                format!("the group \"{g}\"")
            }
        };
        let may: Vec<String> = rows
            .iter()
            .filter(|r| key(&group(r)) == key(&own))
            .filter_map(|r| r["label"].as_str().map(str::to_string))
            .collect();
        let label = account["label"].as_str().unwrap_or("That account");
        let mut text = format!(
            "{label} is in {} and your account is in {}. An agent starts agents only with \
             accounts of its own group, which the user set to keep their use apart; you can \
             still message agents of other groups.",
            said(&theirs),
            said(&own)
        );
        if !may.is_empty() {
            text.push_str(&format!(" Accounts you may use: {}.", may.join(", ")));
        }
        text.push_str(" Ask the user if the work needs another group's account.");
        Err(Notice::new(
            "team_account_group",
            json!({"account": id, "group": theirs, "yours": own, "may": may}),
            text,
        ))
    }

    /// `text` goes from `me` to the chat `to` as a team message, `hops` in its chain: it
    /// waits its turn there as the user's would, and its answer comes back (`wait`: to this
    /// call, when it comes within that many seconds).
    fn deliver(
        self: &Arc<Self>,
        me: &str,
        to: &str,
        text: &str,
        hops: u32,
        wait: Option<u64>,
    ) -> Result<Answer, Notice> {
        let mut chats = self.chats.lock().unwrap();
        let from_name = self.caller_name(&chats, me).ok_or_else(team_off)?;
        let target = chats.get(to).ok_or_else(|| unknown_chat(to))?;
        if target.chat.closed {
            return Err(closed(to));
        }
        let to_name = target.chat.nickname.clone();
        let mut st = self.team.lock().unwrap();
        st.next += 1;
        let id = st.next;
        let (tx, rx) = match wait {
            Some(_) => {
                let (tx, rx) = oneshot::channel();
                (Some(tx), Some(rx))
            }
            None => (None, None),
        };
        st.pending.insert(
            id,
            Pending {
                from: me.to_string(),
                to: to.to_string(),
                hops,
                waiter: tx,
            },
        );
        drop(st);
        let e = chats.get_mut(to).expect("found above");
        e.session.queue.push_back(Waiting {
            from: Some(From {
                key: me.to_string(),
                name: from_name,
                msg: Some(id),
            }),
            hops,
            ..Waiting::new(text, false)
        });
        wake(self, e);
        let queued = e.session.busy || e.session.session_id.is_none();
        drop(chats);
        self.next_turn(to);
        self.with_chat(to, set_waiting);
        let mut sent = json!({"messageId": id.to_string(), "chat": to, "nickname": to_name,
            "status": if queued { "queued" } else { "sent" }});
        match (rx, wait) {
            (Some(rx), Some(seconds)) => Ok(Answer::Wait { rx, seconds, sent }),
            _ => {
                sent["note"] = json!(if is_client(me) {
                    "Call wait_reply with this messageId for the reply."
                } else {
                    "Its answer comes to your chat as a new message when it is ready; or call wait_reply with this messageId."
                });
                Ok(Answer::Now(sent))
            }
        }
    }

    /// The answer `out` of chat `key`'s turn to a team message goes back to who sent it: to its
    /// waiting call, else as a message (one more in the chain).
    pub(super) fn team_answer(self: &Arc<Self>, key: &str, out: (u64, String)) {
        let (msg, text) = out;
        let mut chats = self.chats.lock().unwrap();
        let Some(p) = self.team.lock().unwrap().pending.remove(&msg) else {
            return;
        };
        let name = chats
            .get(key)
            .map_or_else(|| key.to_string(), |e| e.chat.nickname.clone());
        let answer = json!({"messageId": msg.to_string(), "chat": key, "nickname": name,
            "status": "answered", "answer": text});
        let answer = match p.waiter {
            Some(w) => match w.send(Ok(answer)) {
                Ok(()) => return,
                Err(r) => r.unwrap_or_default(),
            },
            None => answer,
        };
        // An outside client has no chat to get it in: kept for its wait_reply.
        if is_client(&p.from) {
            let mut st = self.team.lock().unwrap();
            st.kept.retain(|_, (_, at)| at.elapsed() < KEEP_REPLY);
            st.kept.insert(msg, (answer, std::time::Instant::now()));
            return;
        }
        let Some(e) = chats.get_mut(&p.from).filter(|e| !e.chat.closed) else {
            return;
        };
        let hops = p.hops + 1;
        if hops > limits::hops() {
            chain_stopped(e);
            return;
        }
        let text = if text.trim().is_empty() {
            "(no answer)".to_string()
        } else {
            text
        };
        e.session.queue.push_back(Waiting {
            from: Some(From {
                key: key.to_string(),
                name,
                msg: None,
            }),
            hops,
            ..Waiting::new(text, false)
        });
        wake(self, e);
        drop(chats);
        self.next_turn(&p.from);
        self.with_chat(&p.from, set_waiting);
    }

    /// Chat `e`'s agent could not start (`why`): a call waiting for the answer of a team message
    /// to it hears so at once, `status: "not_started"` with `why` (the start's notice code),
    /// instead of waiting its time out (v2 refused a message to a chat that could not start:
    /// "{name} is closed or could not start"). The message stays in the chat and goes once its
    /// agent starts; its answer then comes as a new message (to an outside client: its
    /// wait_reply).
    pub(in crate::hub) fn team_not_started(&self, e: &Entry, why: &Notice) {
        let mut st = self.team.lock().unwrap();
        let name = &e.chat.nickname;
        for (id, p) in st.pending.iter_mut().filter(|(_, p)| p.to == e.chat.key) {
            let Some(w) = p.waiter.take() else {
                continue;
            };
            let _ = w.send(Ok(json!({
                "messageId": id.to_string(), "chat": e.chat.key, "nickname": name,
                "status": "not_started", "why": why.code,
                "note": format!(
                    "{name} could not start: {} The message waits and goes once it starts; its answer then comes to your chat as a new message, or call wait_reply with this messageId.",
                    why.text.trim()
                ),
            })));
        }
    }

    /// Team message `msg` will get no answer (the user took it back): its waiting call hears
    /// `why`.
    pub(super) fn team_drop(&self, msg: u64, why: Notice) {
        if let Some(p) = self.team.lock().unwrap().pending.remove(&msg)
            && let Some(w) = p.waiter
        {
            let _ = w.send(Err(why));
        }
    }

    /// The user stopped chat `key` (`closing`: closed or deleted it): its chain is cut. What it
    /// waits for ends; what it sent that has not gone is dropped and gets no answer; the
    /// answers waiting in it go. Closing, the team messages waiting in it end too.
    pub(super) fn team_cut(&self, chats: &mut BTreeMap<String, Entry>, key: &str, closing: bool) {
        let mut st = self.team.lock().unwrap();
        let cut: Vec<u64> = st
            .pending
            .iter()
            .filter(|(_, p)| p.from == key || (closing && p.to == key))
            .map(|(&id, _)| id)
            .collect();
        for id in cut {
            let p = st.pending.remove(&id).expect("listed");
            if let Some(w) = p.waiter {
                let why = if p.from == key {
                    stopped(key)
                } else {
                    closed(key)
                };
                let _ = w.send(Err(why));
            }
            if let Some(t) = chats.get_mut(&p.to) {
                let before = t.session.queue.len();
                t.session
                    .queue
                    .retain(|w| w.from.as_ref().and_then(|f| f.msg) != Some(id));
                if t.session.queue.len() != before {
                    set_waiting(t);
                }
                // A turn answering it: its answer goes nowhere.
                if t.session.turn_msg == Some(id) {
                    t.session.turn_msg = None;
                }
            }
        }
        if let Some(e) = chats.get_mut(key) {
            let before = e.session.queue.len();
            e.session
                .queue
                .retain(|w| w.from.as_ref().is_none_or(|f| f.msg.is_some() && !closing));
            if e.session.queue.len() != before {
                set_waiting(e);
            }
        }
    }
}

/// The chats `key` started is closed (or deleted, or open again): theirs say so.
pub(super) fn starter_closed(chats: &mut BTreeMap<String, Entry>, key: &str, closed: bool) {
    for e in chats.values_mut().filter(|e| starter(e) == Some(key)) {
        e.chat.set_starter_closed(closed);
    }
}

/// A chat's team goes off: its token opens nothing from now on, and its chain is cut as when it
/// is closed.
fn team_off_in(hub: &Hub, chats: &mut BTreeMap<String, Entry>, key: &str) {
    if let Some(e) = chats.get_mut(key) {
        e.session.team_token = None;
        e.chat.set_team(false);
    }
    hub.team_cut(chats, key, true);
}

impl Hub {
    /// `chat.team {chat, on}`: the user puts a chat on the team (at once; an agent whose token
    /// a team off took gets the tools again with its next session) or off it (at once).
    pub(super) fn set_team(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let on = args
            .get("on")
            .and_then(Value::as_bool)
            .ok_or_else(|| bad("chat.team needs on"))?;
        let mut chats = self.chats.lock().unwrap();
        let e = Self::find_named(&mut chats, "chat.team", args)?;
        let key = e.chat.key.clone();
        let mut answer = json!({"chat": key, "team": on});
        if on {
            let later = e.session.agent.is_some() && e.session.team_token.is_none();
            e.chat.set_team(true);
            if later {
                answer["note"] =
                    json!("Its agent gets the team tools with its next session (after a restart).");
            }
        } else {
            team_off_in(self, &mut chats, &key);
        }
        self.events.lock().unwrap().list(Self::summaries(&chats));
        Ok(answer)
    }

    /// `team.stop {chat}`: the chat and every open chat its agents started, down the chain,
    /// stop: their turns end, their chains are cut, their team is off.
    pub(super) fn team_stop(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let mut chats = self.chats.lock().unwrap();
        let first = Self::find_named(&mut chats, "team.stop", args)?
            .chat
            .key
            .clone();
        let mut stopped = vec![first];
        let mut at = 0;
        while at < stopped.len() {
            let now = stopped[at].clone();
            at += 1;
            let mut children: Vec<&Entry> = chats
                .values()
                .filter(|e| starter(e) == Some(now.as_str()) && !e.chat.closed)
                .collect();
            children.sort_by_key(|e| number(&e.chat.key));
            for c in children {
                if !stopped.contains(&c.chat.key) {
                    stopped.push(c.chat.key.clone());
                }
            }
        }
        for key in &stopped {
            if let Some(e) = chats.get_mut(key) {
                cancel_perms(e);
                if e.session.busy
                    && let (Some(agent), Some(sid)) = (&e.session.agent, &e.session.session_id)
                {
                    agent.cancel(sid);
                }
            }
            team_off_in(self, &mut chats, key);
        }
        self.events.lock().unwrap().list(Self::summaries(&chats));
        Ok(json!({"chat": stopped[0], "stopped": stopped}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The folder bound holds whichever way the two paths are written: as given, or as
    /// `canonicalize` gives them (on Windows with `\\?\` before the drive), mixed either way.
    #[test]
    fn a_started_chat_stays_in_its_starters_folder_however_the_paths_are_written() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("w");
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir_all(work.join("sub")).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        let real = |p: &Path| {
            std::fs::canonicalize(p)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        let given = |p: &Path| p.to_string_lossy().into_owned();
        let want = plain(std::fs::canonicalize(work.join("sub")).unwrap());
        let never = Never::new(None, &dir.path().join("data"));
        for base in [given(&work), real(&work)] {
            for asked in [
                given(&work.join("sub")),
                real(&work.join("sub")),
                "sub".into(),
            ] {
                assert_eq!(
                    inside(&base, &asked, &[], &never).ok(),
                    Some(want.clone()),
                    "{base} {asked}"
                );
            }
            for asked in [given(&elsewhere), real(&elsewhere), "../elsewhere".into()] {
                let refused = inside(&base, &asked, &[], &never).err().map(|n| n.code);
                assert_eq!(refused, Some("team_folder_outside"), "{base} {asked}");
            }
        }
        assert!(!want.starts_with(r"\\?\"), "given as it is written: {want}");
    }

    /// Besides its own folder and those inside it, an agent starts agents in a known project
    /// itself (not one inside it); never in Faustian's data (`~/.faustian*`, the data root), even
    /// as its own folder or where a chat works; the root and the home only as its own folder, and
    /// what is inside them only as a known project. A worktree the hub made is a work folder.
    #[test]
    fn an_agent_starts_agents_in_a_known_project_and_never_in_faustians_own_places() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let data = dir.path().join("data");
        let work = home.join("w");
        let known = home.join("known");
        let tree = data.join("worktrees").join("w-1");
        for d in [
            &work,
            &known.join("inner"),
            &home.join(".faustian-preview").join("accounts"),
            &tree,
        ] {
            std::fs::create_dir_all(d).unwrap();
        }
        let s = |p: &Path| p.to_string_lossy().into_owned();
        // The computer's root (on Windows, the drive's).
        let top = dir.path().ancestors().last().unwrap().to_path_buf();
        let never = Never::new(Some(&home), &data);
        let all = [s(&known), s(&home), s(&data), s(&tree), s(&top)];
        let code = |base: &Path, asked: &Path| {
            inside(&s(base), &s(asked), &all, &never)
                .err()
                .map(|n| n.code)
        };
        let refused = Some("team_folder_outside");
        assert_eq!(code(&work, &known), None, "a known project");
        assert_eq!(code(&work, &known.join("inner")), refused, "inside one: no");
        for data in [
            home.join(".faustian-preview"),
            home.join(".faustian-preview").join("accounts"),
            data.clone(),
            data.join("worktrees"),
        ] {
            assert_eq!(code(&work, &data), refused, "{}", data.display());
            assert_eq!(code(&data, &data), refused, "{}", data.display());
        }
        for broad in [&home, &top] {
            assert_eq!(code(&work, broad), refused, "{}", broad.display());
            assert_eq!(code(broad, broad), None, "its own: {}", broad.display());
        }
        assert_eq!(code(&home, &home.join("w")), refused, "inside the home: no");
        assert_eq!(code(&home, &known), None, "but a known project");
        assert_eq!(code(&work, &tree), None, "a worktree the hub made");
        assert_eq!(code(&tree, &tree), None);
    }

    #[test]
    fn a_chat_read_by_the_team_gives_messages_and_tool_titles_only() {
        let items = [
            json!({"kind": "user", "text": "look", "attachments": [{"kind": "image",
                "path": "/h/attachments/1-0-a.png"}]}),
            json!({"kind": "permission", "title": "touch /secret", "state": "open"}),
            json!({"kind": "thought", "text": "hmm"}),
            json!({"kind": "tool", "title": "`ls`", "status": "completed", "content": "a\nb"}),
            json!({"kind": "user", "text": "summarize", "label": "Handover"}),
            json!({"kind": "agent", "text": "Done."}),
        ];
        let got: Vec<Value> = items.iter().filter_map(read_item).collect();
        assert_eq!(
            got,
            vec![
                json!({"kind": "user", "text": "look"}),
                json!({"kind": "tool", "title": "`ls`"}),
                json!({"kind": "user", "text": "summarize", "from": "Handover"}),
                json!({"kind": "agent", "text": "Done."}),
            ]
        );
    }

    #[test]
    fn a_chat_waits_for_another_through_a_chain_of_waiting_calls() {
        let mut st = State::default();
        let mut wait = |id: u64, from: &str, to: &str, waits: bool| {
            let waiter = waits.then(|| oneshot::channel().0);
            st.pending.insert(
                id,
                Pending {
                    from: from.into(),
                    to: to.into(),
                    hops: 1,
                    waiter,
                },
            );
        };
        wait(1, "a", "b", true);
        wait(2, "b", "c", true);
        wait(3, "c", "d", false);
        assert!(st.waits_for("a", "c"), "a waits for b, who waits for c");
        assert!(!st.waits_for("c", "a"));
        assert!(!st.waits_for("a", "d"), "c does not wait for d's answer");
    }
}
