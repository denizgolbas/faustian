//! The agent process and its ACP connection: the Rust form of v2's `acp.js`; moved here from
//! `faustiand/src/acp.rs` (#185).

use crate::spec::AgentSpec;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt;
use std::io;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWrite;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
#[cfg(not(windows))]
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot, watch};

/// The ACP version spoken.
pub const PROTOCOL_VERSION: u64 = 1;
/// How long [`Agent::shutdown`] waits after closing stdin before it kills the process tree.
pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(3);
/// How much of the agent's stderr is kept (its end), for the exit report.
const STDERR_TAIL: usize = 2000;
/// After the process ends, how long its stdout and stderr may still be drained: what it wrote
/// last may not have been read yet (a slow machine), but a grandchild that kept a copy of
/// either must not hold the exit report back.
const DRAIN: Duration = Duration::from_millis(500);

/// An ACP session id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionId(pub String);

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A permission request, for [`Agent::answer_permission`] ([`PermissionPolicy::Ask`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PermissionId(pub u64);

/// A request of the agent's for the user to visit a page (ACP's URL elicitation: an MCP
/// server's sign-in), for [`Agent::answer_elicitation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ElicitationId(pub u64);

/// One choice of a permission request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermOption {
    pub id: String,
    pub name: String,
    /// `allow_once`, `allow_always`, `reject_once` or `reject_always`.
    pub kind: String,
}

/// How a permission request was answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermAnswer {
    /// This option was chosen.
    Selected(String),
    /// Cancelled: refused without choosing (no fitting option, or nobody to ask).
    Cancelled,
}

/// How permission requests (the agent wants to run a tool) are answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionPolicy {
    /// The caller answers each one ([`Agent::answer_permission`]).
    Ask,
    /// "Allow once" (never "always", which the agent would keep in its own settings beyond this
    /// session); cancelled if there is no such choice.
    AllowOnce,
    /// "Reject once"; cancelled if there is no such choice.
    Reject,
}

/// What the agent reports, in the order it said it. Every event but `Auth` and `Exited` names
/// its session.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// A piece of the answer (`agent_message_chunk` with text).
    Text { session: SessionId, text: String },
    /// A piece of its reasoning (`agent_thought_chunk` with text).
    Thought { session: SessionId, text: String },
    /// A tool call starts (`tool_call`).
    ToolCall {
        session: SessionId,
        id: String,
        title: String,
        kind: String,
        status: String,
        /// The update as the agent sent it (`rawInput`, `content`, `locations`, `_meta` …).
        update: Value,
    },
    /// A tool call changes (`tool_call_update`); unchanged fields are `None`.
    ToolCallUpdate {
        session: SessionId,
        id: String,
        status: Option<String>,
        title: Option<String>,
        /// The update as the agent sent it (only the fields that changed).
        update: Value,
    },
    /// The agent asked to run a tool. `answered` says how the policy answered it already;
    /// `None` ([`PermissionPolicy::Ask`]): waiting for [`Agent::answer_permission`].
    Permission {
        session: SessionId,
        id: PermissionId,
        title: String,
        options: Vec<PermOption>,
        answered: Option<PermAnswer>,
        /// The request's `toolCall` as the agent sent it (`kind`, `rawInput` …), for a card
        /// that shows what the tool would do.
        tool_call: Value,
    },
    /// Any other `session/update` (plan, usage, mode, commands …), as the agent sent it.
    Other { session: SessionId, update: Value },
    /// The agent hands over a page for the user to visit (ACP `elicitation/create` in `url`
    /// mode: Claude's adapter does so for an MCP server's sign-in), waiting for
    /// [`Agent::answer_elicitation`]. `message` is its own words ("Authenticate with MCP server
    /// x"); `elicitation_id` the agent's id, which `ElicitationDone` names. Any other mode is
    /// declined here, unseen.
    Elicitation {
        session: SessionId,
        id: ElicitationId,
        url: String,
        message: String,
        elicitation_id: String,
    },
    /// The agent says a page it handed over is done with (ACP `elicitation/complete`: the
    /// sign-in went through).
    ElicitationDone { elicitation_id: String },
    /// A turn ended (the answer to `session/prompt`), after all of its updates. `usage`: what
    /// the answer says the turn spent, as the agent gives it (ACP's `usage`, with the agent's
    /// `_meta` beside it as `meta`: Claude's adapter splits it by model there); null when it
    /// says nothing.
    TurnEnded {
        session: SessionId,
        stop: StopReason,
        usage: Value,
    },
    /// A turn failed: the agent answered `session/prompt` with an error; `data`, the error's
    /// own (null when none: Claude's adapter says `{errorKind, rateLimit?}`); `sign_in`, that
    /// the error is ACP's `authRequired` ([`AgentError::is_auth_required`]: the account must
    /// sign in again).
    TurnFailed {
        session: SessionId,
        error: String,
        data: Value,
        sign_in: bool,
    },
    /// Who the agent process itself is signed in as (Claude's adapter's `_auth/status_update`,
    /// for the whole process, not a session): `kind` is `account`, `api_key`, `gateway`,
    /// `external` or `none` (signed out); `label` its own words for it ("Claude Max",
    /// "Anthropic API key"). Nothing else of the login (no e-mail) is kept. An agent that cannot
    /// tell says nothing.
    Auth { kind: String, label: String },
    /// The agent answered a message steered into `session`'s running turn ([`Agent::steer`],
    /// by its `tag`): `injected` when it took it in. In the agent's order, so what it says after
    /// taking the message comes after this.
    Steered {
        session: SessionId,
        tag: u64,
        injected: bool,
    },
    /// The process ended. The last event: the receiver ends after it.
    Exited {
        code: Option<i32>,
        stderr_tail: String,
    },
}

/// Why a turn ended (`session/prompt`'s `stopReason`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    MaxTurnRequests,
    Refusal,
    Cancelled,
    Other(String),
}

impl StopReason {
    fn parse(s: &str) -> Self {
        match s {
            "end_turn" => Self::EndTurn,
            "max_tokens" => Self::MaxTokens,
            "max_turn_requests" => Self::MaxTurnRequests,
            "refusal" => Self::Refusal,
            "cancelled" => Self::Cancelled,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::EndTurn => "end_turn",
            Self::MaxTokens => "max_tokens",
            Self::MaxTurnRequests => "max_turn_requests",
            Self::Refusal => "refusal",
            Self::Cancelled => "cancelled",
            Self::Other(s) => s,
        }
    }
}

/// Options of a new session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionOpts {
    /// Whether the agent keeps the session's transcript on disk (in the account's folder).
    /// `false` is passed to Claude Code's adapter as `_meta.claudeCode.options.persistSession`;
    /// other agents ignore it.
    pub persist: bool,
    /// The MCP servers the session gets (ACP `mcpServers`: `{name, command, args, env: [{name,
    /// value}]}` for a stdio one); none by default.
    pub mcp_servers: Vec<Value>,
}

impl Default for SessionOpts {
    fn default() -> Self {
        Self {
            persist: true,
            mcp_servers: Vec::new(),
        }
    }
}

/// How the process ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitInfo {
    /// The exit code; `None` when it was ended by a signal.
    pub code: Option<i32>,
    /// It did not end within the grace time after stdin closed and was killed.
    pub killed: bool,
    pub stderr_tail: String,
}

#[derive(Debug)]
pub enum AgentError {
    /// Something needed to start the agent is not installed; the text says how to fix it.
    Missing(String),
    /// The process could not be started.
    Spawn(io::Error),
    /// The process ended (before or while answering).
    Exited {
        code: Option<i32>,
        stderr_tail: String,
    },
    /// The agent answered with a JSON-RPC error.
    Rpc { code: i64, message: String },
    /// The agent's answer is not what ACP says.
    Protocol(String),
}

impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(s) => f.write_str(s),
            Self::Spawn(e) => write!(f, "the agent could not be started: {e}"),
            Self::Exited { code, stderr_tail } => {
                match code {
                    Some(c) => write!(f, "the agent process exited (code {c})")?,
                    None => write!(f, "the agent process was ended by a signal")?,
                }
                let last = stderr_tail.trim();
                if !last.is_empty() {
                    write!(f, ": {last}")?;
                }
                Ok(())
            }
            Self::Rpc { code, message } => {
                write!(f, "the agent answered with error {code}: {message}")
            }
            Self::Protocol(s) => write!(f, "unexpected answer from the agent: {s}"),
        }
    }
}

impl std::error::Error for AgentError {}

/// The JSON-RPC code ACP gives `authRequired` (also other errors': Claude's adapter says its
/// usage limit with it).
pub const AUTH_REQUIRED_CODE: i64 = -32000;

/// The notification Claude's adapter says who its process is signed in as with
/// ([`AgentEvent::Auth`]).
pub const AUTH_STATUS_METHOD: &str = "_auth/status_update";

impl AgentError {
    /// Whether this is ACP's `authRequired`: its code and its words, "Authentication required"
    /// (with more after a colon at times; Claude's adapter fails a turn with it when the
    /// account's sign-in has ended).
    pub fn is_auth_required(&self) -> bool {
        matches!(self, Self::Rpc { code, message }
            if *code == AUTH_REQUIRED_CODE && message.starts_with("Authentication required"))
    }
}

type Reply = Result<Value, AgentError>;

enum Out {
    Line(String),
    Close,
}

struct Pending {
    tx: oneshot::Sender<Reply>,
    /// A `session/prompt` of this session: its answer is also an event.
    turn: Option<SessionId>,
    /// A `_session/steering` into this session, by the caller's tag: its answer is also an
    /// event ([`AgentEvent::Steered`]).
    steer: Option<(SessionId, u64)>,
}

#[derive(Default)]
struct State {
    pending: HashMap<u64, Pending>,
    /// Set once the process has ended: (code, stderr tail).
    dead: Option<(Option<i32>, String)>,
}

struct Shared {
    out: mpsc::UnboundedSender<Out>,
    state: Mutex<State>,
    next_id: AtomicU64,
    /// Permission requests waiting for an answer: our id → the agent's JSON-RPC id.
    perms: Mutex<HashMap<u64, Value>>,
    next_perm: AtomicU64,
    /// Elicitations waiting for an answer: our id → the agent's JSON-RPC id.
    elicits: Mutex<HashMap<u64, Value>>,
    stderr: Mutex<String>,
    /// Taken when the process has ended, so the receiver ends after [`AgentEvent::Exited`].
    events: Mutex<Option<mpsc::UnboundedSender<AgentEvent>>>,
    policy: PermissionPolicy,
    /// Sessions being loaded: the history the agent replays for them is not reported.
    loading: Mutex<std::collections::HashSet<String>>,
    /// Each session's settings as the agent last gave them (ACP `configOptions`).
    options: Mutex<HashMap<String, Value>>,
}

impl Shared {
    fn new(
        out: mpsc::UnboundedSender<Out>,
        events: mpsc::UnboundedSender<AgentEvent>,
        policy: PermissionPolicy,
    ) -> Self {
        Shared {
            out,
            state: Mutex::new(State::default()),
            next_id: AtomicU64::new(1),
            perms: Mutex::new(HashMap::new()),
            next_perm: AtomicU64::new(1),
            elicits: Mutex::new(HashMap::new()),
            stderr: Mutex::new(String::new()),
            events: Mutex::new(Some(events)),
            policy,
            loading: Mutex::new(std::collections::HashSet::new()),
            options: Mutex::new(HashMap::new()),
        }
    }

    /// Keeps `result`'s `configOptions` (a session/new, session/load or set answer) for `session`.
    /// The session's mode setting (category `mode`) is `mode` now, as the agent said.
    fn mode_now(&self, session: &str, mode: &str) {
        let mut options = self.options.lock().unwrap();
        let rows = options.get_mut(session).and_then(Value::as_array_mut);
        for row in rows.into_iter().flatten() {
            if row["category"] == "mode" {
                row["currentValue"] = json!(mode);
            }
        }
    }

    fn keep_options(&self, session: &str, result: &Value) {
        if let Some(o) = result.get("configOptions").filter(|o| o.is_array()) {
            self.options
                .lock()
                .unwrap()
                .insert(session.to_string(), o.clone());
        }
    }
}

impl Shared {
    /// `false` if nobody receives events (any more).
    fn emit(&self, event: AgentEvent) -> bool {
        self.events
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|tx| tx.send(event).is_ok())
    }

    fn send(&self, msg: Value) {
        let _ = self.out.send(Out::Line(msg.to_string()));
    }

    fn exited_error(&self) -> AgentError {
        let st = self.state.lock().unwrap();
        let (code, stderr_tail) = st.dead.clone().unwrap_or((None, String::new()));
        AgentError::Exited { code, stderr_tail }
    }

    async fn request(&self, method: &str, params: Value, turn: Option<SessionId>) -> Reply {
        self.request_as(method, params, turn, None).await
    }

    async fn request_as(
        &self,
        method: &str,
        params: Value,
        turn: Option<SessionId>,
        steer: Option<(SessionId, u64)>,
    ) -> Reply {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        {
            let mut st = self.state.lock().unwrap();
            if let Some((code, stderr_tail)) = st.dead.clone() {
                return Err(AgentError::Exited { code, stderr_tail });
            }
            st.pending.insert(id, Pending { tx, turn, steer });
        }
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        match rx.await {
            Ok(r) => r,
            Err(_) => Err(self.exited_error()),
        }
    }

    fn notify(&self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// One message from the agent, on the reader task: events go out in the agent's order.
    fn dispatch(&self, msg: Value) {
        let method = msg.get("method").and_then(Value::as_str);
        let id = msg.get("id").filter(|v| !v.is_null()).cloned();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match (method, id) {
            (Some(m), Some(id)) => self.agent_request(m, id, params),
            (Some("session/update"), None) => self.session_update(params),
            (Some(AUTH_STATUS_METHOD), None) => {
                let status = &params["authStatus"];
                if let Some(kind) = status["kind"].as_str() {
                    self.emit(AgentEvent::Auth {
                        kind: kind.to_string(),
                        label: status["label"].as_str().unwrap_or("").to_string(),
                    });
                }
            }
            (Some("elicitation/complete"), None) => {
                self.emit(AgentEvent::ElicitationDone {
                    elicitation_id: str_of(&params, "elicitationId"),
                });
            }
            (Some(_), None) => {}
            (None, Some(id)) => {
                let Some(n) = id.as_u64() else { return };
                let Some(p) = self.state.lock().unwrap().pending.remove(&n) else {
                    return;
                };
                let data = msg
                    .get("error")
                    .and_then(|e| e.get("data"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let reply = match msg.get("error") {
                    Some(e) => Err(AgentError::Rpc {
                        code: e.get("code").and_then(Value::as_i64).unwrap_or(0),
                        message: e
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown error")
                            .to_string(),
                    }),
                    None => Ok(msg.get("result").cloned().unwrap_or_else(|| json!({}))),
                };
                if let Some(session) = p.turn {
                    self.emit(match &reply {
                        Ok(r) => AgentEvent::TurnEnded {
                            session,
                            stop: stop_reason(r)
                                .unwrap_or_else(|| StopReason::Other(String::new())),
                            usage: turn_usage(r),
                        },
                        Err(e) => AgentEvent::TurnFailed {
                            session,
                            error: e.to_string(),
                            data,
                            sign_in: e.is_auth_required(),
                        },
                    });
                }
                if let Some((session, tag)) = p.steer {
                    let injected = matches!(&reply, Ok(r) if r["outcome"] == "injected");
                    self.emit(AgentEvent::Steered {
                        session,
                        tag,
                        injected,
                    });
                }
                let _ = p.tx.send(reply);
            }
            (None, None) => {}
        }
    }

    fn session_update(&self, params: Value) {
        let session = SessionId(str_of(&params, "sessionId"));
        // The replay of a session being loaded: the caller has that history already.
        if self.loading.lock().unwrap().contains(&session.0) {
            return;
        }
        let update = params.get("update").cloned().unwrap_or(Value::Null);
        let kind = update
            .get("sessionUpdate")
            .and_then(Value::as_str)
            .unwrap_or("");
        let text = update.get("content").and_then(|c| {
            (c.get("type")?.as_str()? == "text")
                .then(|| c.get("text")?.as_str().map(String::from))?
        });
        let event = match (kind, text) {
            ("agent_message_chunk", Some(text)) => AgentEvent::Text { session, text },
            ("agent_thought_chunk", Some(text)) => AgentEvent::Thought { session, text },
            ("tool_call", _) => AgentEvent::ToolCall {
                session,
                id: str_of(&update, "toolCallId"),
                title: str_of(&update, "title"),
                kind: opt_str(&update, "kind").unwrap_or_else(|| "other".into()),
                status: opt_str(&update, "status").unwrap_or_else(|| "pending".into()),
                update,
            },
            ("tool_call_update", _) => AgentEvent::ToolCallUpdate {
                session,
                id: str_of(&update, "toolCallId"),
                status: opt_str(&update, "status"),
                title: opt_str(&update, "title"),
                update,
            },
            _ => {
                // Settings changed by the agent itself (not by a subagent's tool call).
                let own = update["_meta"]["claudeCode"]["parentToolUseId"].is_null();
                if kind == "config_option_update" && own {
                    self.keep_options(&session.0, &update);
                }
                // The mode Claude Code went to by itself (Auto mode unavailable, a plan
                // approved): said only so, not as a settings update.
                if let ("current_mode_update", true, Some(mode)) =
                    (kind, own, update["currentModeId"].as_str())
                {
                    self.mode_now(&session.0, mode);
                }
                AgentEvent::Other { session, update }
            }
        };
        self.emit(event);
    }

    /// A request from the agent. Only permission requests are understood; anything else is
    /// answered "method not found" (we announced no file system or terminal capability).
    fn agent_request(&self, method: &str, id: Value, params: Value) {
        if method == "elicitation/create" {
            self.elicitation(id, params);
            return;
        }
        if method != "session/request_permission" {
            self.send(json!({"jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": format!("Method not found: {method}")}}));
            return;
        }
        let options: Vec<PermOption> = params
            .get("options")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|o| PermOption {
                        id: str_of(o, "optionId"),
                        name: str_of(o, "name"),
                        kind: str_of(o, "kind"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let pick = |kind: &str| {
            options
                .iter()
                .find(|o| o.kind == kind)
                .map_or(PermAnswer::Cancelled, |o| {
                    PermAnswer::Selected(o.id.clone())
                })
        };
        let answered = match self.policy {
            PermissionPolicy::AllowOnce => Some(pick("allow_once")),
            PermissionPolicy::Reject => Some(pick("reject_once")),
            PermissionPolicy::Ask => None,
        };
        let perm = self.next_perm.fetch_add(1, Ordering::Relaxed);
        if answered.is_none() {
            self.perms.lock().unwrap().insert(perm, id.clone());
        }
        let call = params.get("toolCall").cloned().unwrap_or(Value::Null);
        let heard = self.emit(AgentEvent::Permission {
            session: SessionId(str_of(&params, "sessionId")),
            id: PermissionId(perm),
            title: str_of(&call, "title"),
            options,
            answered: answered.clone(),
            tool_call: call.clone(),
        });
        match answered {
            Some(a) => self.send(permission_answer(&id, &a)),
            None if !heard => {
                // Nobody listens, so nobody could answer.
                self.perms.lock().unwrap().remove(&perm);
                self.send(permission_answer(&id, &PermAnswer::Cancelled));
            }
            None => {}
        }
    }

    /// `elicitation/create`: a page in `url` mode waits for [`Agent::answer_elicitation`]; any
    /// other mode, or one nobody listens to, is declined at once.
    fn elicitation(&self, id: Value, params: Value) {
        let url = str_of(&params, "url");
        if params["mode"] != "url" || url.is_empty() {
            self.send(elicitation_answer(&id, "decline"));
            return;
        }
        let ours = self.next_perm.fetch_add(1, Ordering::Relaxed);
        self.elicits.lock().unwrap().insert(ours, id.clone());
        let heard = self.emit(AgentEvent::Elicitation {
            session: SessionId(str_of(&params, "sessionId")),
            id: ElicitationId(ours),
            url,
            message: str_of(&params, "message"),
            elicitation_id: str_of(&params, "elicitationId"),
        });
        if !heard {
            self.elicits.lock().unwrap().remove(&ours);
            self.send(elicitation_answer(&id, "cancel"));
        }
    }

    /// The process has ended: every waiting request fails, and later ones fail at once.
    fn finish(&self, code: Option<i32>) {
        let tail = self.stderr.lock().unwrap().clone();
        let pending: Vec<Pending> = {
            let mut st = self.state.lock().unwrap();
            st.dead = Some((code, tail.clone()));
            st.pending.drain().map(|(_, p)| p).collect()
        };
        for p in pending {
            let _ = p.tx.send(Err(AgentError::Exited {
                code,
                stderr_tail: tail.clone(),
            }));
        }
        self.perms.lock().unwrap().clear();
        self.emit(AgentEvent::Exited {
            code,
            stderr_tail: tail,
        });
        self.events.lock().unwrap().take();
    }
}

/// The agent's stderr, read into `shared`'s tail (its last [`STDERR_TAIL`] bytes), for the exit
/// report: why an agent that did not start did not.
async fn keep_stderr(mut stderr: impl tokio::io::AsyncRead + Unpin, shared: Arc<Shared>) {
    let mut buf = [0u8; 4096];
    while let Ok(n) = stderr.read(&mut buf).await {
        if n == 0 {
            break;
        }
        let mut tail = shared.stderr.lock().unwrap();
        tail.push_str(&String::from_utf8_lossy(&buf[..n]));
        if tail.len() > STDERR_TAIL {
            let mut cut = tail.len() - STDERR_TAIL;
            while !tail.is_char_boundary(cut) {
                cut += 1;
            }
            tail.drain(..cut);
        }
    }
}

/// The process ended with `code`: its stdout and stderr readers get until [`DRAIN`] from now to
/// read what it wrote last (on a slow machine its last words on stderr, why it did not start,
/// may not have been read yet), then are cut; then the exit is reported, with the stderr tail.
async fn report_exit(
    shared: &Shared,
    code: Option<i32>,
    readers: [tokio::task::JoinHandle<()>; 2],
) {
    let until = tokio::time::Instant::now() + DRAIN;
    for mut r in readers {
        if tokio::time::timeout_at(until, &mut r).await.is_err() {
            r.abort();
        }
    }
    shared.finish(code);
}

/// What a `session/prompt` answer says the turn spent: its `usage`, and its `_meta` as `meta`
/// when there is one; null when it has no `usage`.
fn turn_usage(result: &Value) -> Value {
    match result.get("usage") {
        Some(u) if u.is_object() => {
            let mut v = json!({"usage": u});
            if let Some(m) = result.get("_meta").filter(|m| m.is_object()) {
                v["meta"] = m.clone();
            }
            v
        }
        _ => Value::Null,
    }
}

fn stop_reason(result: &Value) -> Option<StopReason> {
    result
        .get("stopReason")
        .and_then(Value::as_str)
        .map(StopReason::parse)
}

fn permission_answer(id: &Value, answer: &PermAnswer) -> Value {
    let outcome = match answer {
        PermAnswer::Selected(o) => json!({"outcome": "selected", "optionId": o}),
        PermAnswer::Cancelled => json!({"outcome": "cancelled"}),
    };
    json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}})
}

/// ACP's answer to `elicitation/create`: `accept`, `decline` or `cancel`.
fn elicitation_answer(id: &Value, action: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"action": action}})
}

fn opt_str(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(String::from)
}

fn str_of(v: &Value, key: &str) -> String {
    opt_str(v, key).unwrap_or_default()
}

/// A running agent process with its ACP connection. `Send + Sync`; every method takes `&self`,
/// so one task can wait in [`Agent::prompt`] while another calls [`Agent::cancel`].
pub struct Agent {
    shared: Arc<Shared>,
    pid: Option<u32>,
    /// `Some(code)` once the process has ended.
    exit: watch::Receiver<Option<Option<i32>>>,
    init: Value,
    stopping: AtomicBool,
    killed: AtomicBool,
    /// Windows: the job it runs in ([`AgentSpec::job`]), when it could be put in it.
    #[cfg(windows)]
    job: Option<Arc<crate::win::Job>>,
}

impl Agent {
    /// Starts the process and performs the ACP handshake (`initialize`). Events come on the
    /// returned receiver until [`AgentEvent::Exited`].
    pub async fn start(
        spec: AgentSpec,
        policy: PermissionPolicy,
    ) -> Result<(Agent, mpsc::UnboundedReceiver<AgentEvent>), AgentError> {
        // Only what the allow-list names, and what the spec sets on top.
        let mut env: Vec<(std::ffi::OsString, std::ffi::OsString)> = Vec::new();
        for k in &spec.keep_env {
            if let Some(v) = std::env::var_os(k) {
                env.push((k.into(), v));
            }
        }
        for (k, v) in &spec.env {
            env.push((k.into(), v.into()));
        }
        #[cfg(not(windows))]
        let (pid, stdin, stdout, stderr, ended) = {
            let mut cmd = Command::new(&spec.executable);
            cmd.args(&spec.args)
                .current_dir(&spec.cwd)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true)
                .env_clear()
                .envs(env);
            // Its own process group, so stopping it ends everything it started.
            cmd.process_group(0);
            // Its cgroup, before it runs anything: what it starts is born in it (o29j8t).
            #[cfg(target_os = "linux")]
            if let Some(procs) = &spec.cgroup {
                join_cgroup(&mut cmd, procs)?;
            }
            let mut child = cmd.spawn().map_err(AgentError::Spawn)?;
            let pid = child.id();
            let stdin = child.stdin.take().expect("piped stdin");
            let stdout = child.stdout.take().expect("piped stdout");
            let stderr = child.stderr.take().expect("piped stderr");
            let ended = async move { child.wait().await.ok().and_then(|s| s.code()) };
            (pid, stdin, stdout, stderr, ended)
        };
        // Started here: only its own pipes go to it, and it runs in its job from its first
        // instruction (o29j8t, [`crate::win`]).
        #[cfg(windows)]
        let (pid, stdin, stdout, stderr, ended, job) = {
            let s = crate::win::spawn(&spec, &env).map_err(AgentError::Spawn)?;
            for pipe in [&s.stdin, &s.stdout, &s.stderr] {
                // Its end is open already: this returns at once.
                pipe.connect().await.map_err(AgentError::Spawn)?;
            }
            let ended = crate::win::wait(s.process);
            (Some(s.pid), s.stdin, s.stdout, s.stderr, ended, s.job)
        };

        let (out_tx, out_rx) = mpsc::unbounded_channel();
        let (ev_tx, ev_rx) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared::new(out_tx, ev_tx, policy));

        tokio::spawn(write_lines(stdin, out_rx));
        let stderr_reader = tokio::spawn(keep_stderr(stderr, shared.clone()));
        let reader = {
            let shared = shared.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    // Anything that is not one JSON message per line is skipped.
                    if let Ok(msg) = serde_json::from_str::<Value>(line.trim()) {
                        shared.dispatch(msg);
                    }
                }
            })
        };
        let (exit_tx, exit_rx) = watch::channel(None);
        {
            let shared = shared.clone();
            tokio::spawn(async move {
                let code = ended.await;
                report_exit(&shared, code, [reader, stderr_reader]).await;
                let _ = exit_tx.send(Some(code));
            });
        }

        let mut agent = Agent {
            shared,
            pid,
            exit: exit_rx,
            init: Value::Null,
            stopping: AtomicBool::new(false),
            killed: AtomicBool::new(false),
            #[cfg(windows)]
            job,
        };
        agent.init = agent
            .shared
            .request(
                "initialize",
                json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    // `subagents`: Claude's adapter reports a subagent as its own updates
                    // (`subagent_update`, `session_message`, its session's tool calls), not as
                    // one opaque tool call. `session.compaction`: a compaction reports its start
                    // and its end as its own updates (`compaction_update`), not as a tool call that
                    // never ends when the compaction is cut short. `elicitation.url`: the agent may
                    // hand over a page for the user to visit (an MCP server's sign-in).
                    // `_meta.terminal_output(_delta)`: a command the agent runs itself comes with
                    // what it printed, in pieces as they come, in its tool call's `_meta`
                    // (`terminal_info`, `terminal_output_delta`, `terminal_exit`; Claude's and
                    // Codex's adapters), for the hub to show (m8yolw). `terminal` stays false:
                    // the agent runs its commands, the hub runs none for it.
                    "clientCapabilities": {
                        "fs": {"readTextFile": false, "writeTextFile": false},
                        "terminal": false,
                        "_meta": {"terminal_output": true, "terminal_output_delta": true},
                        "subagents": {},
                        "session": {"compaction": {}, "notices": {}},
                        "elicitation": {"url": {}}
                    },
                    "clientInfo": {"name": "faustian", "title": "Faustian", "version": env!("CARGO_PKG_VERSION")}
                }),
                None,
            )
            .await?;
        Ok((agent, ev_rx))
    }

    /// The agent's answer to `initialize` (its capabilities, auth methods, name).
    pub fn init_result(&self) -> &Value {
        &self.init
    }

    /// The process id it was started with.
    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// Windows: whether it runs in the job its spec gave ([`AgentSpec::job`]); not when there
    /// was none, or the system would not put it in it.
    #[cfg(windows)]
    pub fn in_job(&self) -> bool {
        self.job.is_some()
    }

    /// Kills it and everything it started: on Windows its job when it runs in one (what a
    /// parent that ended left goes too), else its process group (Unix) or tree (Windows).
    fn kill_tree(&self) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate();
            return;
        }
        kill_tree(self.pid);
    }

    /// Opens a session working in `cwd` (`session/new`, with `opts`' MCP servers).
    pub async fn new_session(
        &self,
        cwd: &Path,
        opts: &SessionOpts,
    ) -> Result<SessionId, AgentError> {
        let mut params = json!({"cwd": cwd.to_string_lossy(), "mcpServers": opts.mcp_servers});
        if !opts.persist {
            params["_meta"] = json!({"claudeCode": {"options": {"persistSession": false}}});
        }
        let r = self.shared.request("session/new", params, None).await?;
        let id = r
            .get("sessionId")
            .and_then(Value::as_str)
            .map(|s| SessionId(s.to_string()))
            .ok_or_else(|| AgentError::Protocol(format!("session/new gave no sessionId: {r}")))?;
        self.shared.keep_options(&id.0, &r);
        Ok(id)
    }

    /// The session's settings (model, mode, effort) as the agent last gave them: ACP
    /// `configOptions` from opening or loading it, or from [`Agent::set_config_option`]; `Null`
    /// when it gave none. A `config_option_update` it sends later is kept too (and comes as
    /// [`AgentEvent::Other`]).
    pub fn config_options(&self, session: &SessionId) -> Value {
        self.shared
            .options
            .lock()
            .unwrap()
            .get(&session.0)
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// Sets one of the session's settings (`session/set_config_option`); the settings as they
    /// are now (the agent's `configOptions`).
    pub async fn set_config_option(
        &self,
        session: &SessionId,
        config_id: &str,
        value: &str,
    ) -> Result<Value, AgentError> {
        let r = self
            .shared
            .request(
                "session/set_config_option",
                json!({"sessionId": session.0, "configId": config_id, "value": value}),
                None,
            )
            .await?;
        self.shared.keep_options(&session.0, &r);
        Ok(self.config_options(session))
    }

    /// Whether the agent takes a message into a running turn (`_meta.steering.supported` in
    /// its `initialize` answer).
    pub fn can_steer(&self) -> bool {
        self.init["_meta"]["steering"]["supported"] == true
    }

    /// Puts `text` into `session`'s running turn (`_session/steering`). True when the agent
    /// took it in; false when it did not (no turn running, say), and then the message is
    /// still the caller's to send. The answer is also an event, [`AgentEvent::Steered`] with
    /// `tag`, in its place among the agent's updates. Check [`Agent::can_steer`] first.
    pub async fn steer(
        &self,
        session: &SessionId,
        text: &str,
        tag: u64,
    ) -> Result<bool, AgentError> {
        let r = self
            .shared
            .request_as(
                "_session/steering",
                json!({
                    "sessionId": session.0,
                    "prompt": [{"type": "text", "text": text}],
                    "_meta": {"steering": {"idleBehavior": "promptRequired"}},
                }),
                None,
                Some((session.clone(), tag)),
            )
            .await?;
        Ok(r["outcome"] == "injected")
    }

    /// Whether the agent takes images in a message (`agentCapabilities.promptCapabilities.image`);
    /// else an image goes as a link to its file.
    pub fn takes_images(&self) -> bool {
        self.init["agentCapabilities"]["promptCapabilities"]["image"] == true
    }

    /// Whether the agent can load a session it had before (`agentCapabilities.loadSession`).
    pub fn can_load_session(&self) -> bool {
        self.init["agentCapabilities"]["loadSession"] == true
    }

    /// Takes up `session` again (`session/load`), working in `cwd`. The history the agent
    /// replays while loading is not reported (the caller has it). Check
    /// [`Agent::can_load_session`] first.
    pub async fn load_session(&self, session: &SessionId, cwd: &Path) -> Result<(), AgentError> {
        self.load_session_with(session, cwd, &[]).await
    }

    /// [`Agent::load_session`] with these MCP servers (as [`SessionOpts::mcp_servers`]).
    pub async fn load_session_with(
        &self,
        session: &SessionId,
        cwd: &Path,
        mcp_servers: &[Value],
    ) -> Result<(), AgentError> {
        self.shared
            .loading
            .lock()
            .unwrap()
            .insert(session.0.clone());
        let r = self
            .shared
            .request(
                "session/load",
                json!({"sessionId": session.0, "cwd": cwd.to_string_lossy(), "mcpServers": mcp_servers}),
                None,
            )
            .await;
        self.shared.loading.lock().unwrap().remove(&session.0);
        let r = r?;
        self.shared.keep_options(&session.0, &r);
        Ok(())
    }

    /// Sends a message and waits for the turn to end. The answer streams as events meanwhile,
    /// and the end comes as [`AgentEvent::TurnEnded`] (or `TurnFailed`) after the turn's last
    /// update, before this returns: drive a chat's state from the events.
    pub async fn prompt(&self, session: &SessionId, text: &str) -> Result<StopReason, AgentError> {
        self.prompt_blocks(session, vec![json!({"type": "text", "text": text})])
            .await
    }

    /// [`Agent::prompt`] with the message as ACP content blocks (text, `image`,
    /// `resource_link`…), as the agent takes them ([`Agent::takes_images`]).
    pub async fn prompt_blocks(
        &self,
        session: &SessionId,
        blocks: Vec<Value>,
    ) -> Result<StopReason, AgentError> {
        let r = self
            .shared
            .request(
                "session/prompt",
                json!({"sessionId": session.0, "prompt": blocks}),
                Some(session.clone()),
            )
            .await?;
        stop_reason(&r)
            .ok_or_else(|| AgentError::Protocol(format!("session/prompt gave no stopReason: {r}")))
    }

    /// Asks the agent to stop the running turn (`session/cancel`); the turn then ends with
    /// [`StopReason::Cancelled`].
    pub fn cancel(&self, session: &SessionId) {
        self.shared
            .notify("session/cancel", json!({"sessionId": session.0}));
    }

    /// Lets the session's running turn go: the `session/prompt`s it waits on still get their
    /// answer when it comes, but that answer is no longer a [`AgentEvent::TurnEnded`] or
    /// `TurnFailed` (an agent that did not answer a stop, given up by its caller: its late end
    /// must not end the next turn).
    pub fn let_turn_go(&self, session: &SessionId) {
        let mut state = self.shared.state.lock().unwrap();
        for p in state.pending.values_mut() {
            if p.turn.as_ref() == Some(session) {
                p.turn = None;
            }
        }
    }

    /// Answers a permission request that is waiting ([`PermissionPolicy::Ask`]). Unknown or
    /// already answered ids are ignored.
    pub fn answer_permission(&self, id: PermissionId, answer: PermAnswer) {
        if let Some(rpc_id) = self.shared.perms.lock().unwrap().remove(&id.0) {
            self.shared.send(permission_answer(&rpc_id, &answer));
        }
    }

    /// Answers a page the agent handed over ([`AgentEvent::Elicitation`]): `accept` (the user
    /// opens it), `decline` or `cancel`. Unknown or already answered ids are ignored.
    pub fn answer_elicitation(&self, id: ElicitationId, action: &str) {
        if let Some(rpc_id) = self.shared.elicits.lock().unwrap().remove(&id.0) {
            self.shared.send(elicitation_answer(&rpc_id, action));
        }
    }

    /// Whether the process has ended.
    pub fn has_exited(&self) -> bool {
        self.exit.borrow().is_some()
    }

    /// Ends the agent cleanly: stdin is closed (an ACP agent exits on end of input), and after
    /// [`SHUTDOWN_GRACE`] the process and everything it started are killed. Calling it again
    /// (or after the process ended) just reports how it ended.
    pub async fn shutdown(&self) -> ExitInfo {
        self.shutdown_with(SHUTDOWN_GRACE).await
    }

    /// [`Agent::shutdown`] with another grace time.
    pub async fn shutdown_with(&self, grace: Duration) -> ExitInfo {
        let first = !self.stopping.swap(true, Ordering::SeqCst);
        let mut exit = self.exit.clone();
        if first {
            let _ = self.shared.out.send(Out::Close);
            let ended = tokio::time::timeout(grace, exit.wait_for(Option::is_some))
                .await
                .is_ok();
            // What it started goes too, whether or not it ended by itself.
            self.kill_tree();
            if !ended {
                self.killed.store(true, Ordering::SeqCst);
            }
        }
        let _ = exit.wait_for(Option::is_some).await;
        let code = exit.borrow().unwrap_or(None);
        ExitInfo {
            code,
            killed: self.killed.load(Ordering::SeqCst),
            stderr_tail: self.shared.stderr.lock().unwrap().clone(),
        }
    }
}

impl Drop for Agent {
    /// An agent dropped without [`Agent::shutdown`] is killed with everything it started.
    fn drop(&mut self) {
        if !self.stopping.load(Ordering::SeqCst) && !self.has_exited() {
            self.kill_tree();
        }
    }
}

async fn write_lines(mut stdin: impl AsyncWrite + Unpin, mut rx: mpsc::UnboundedReceiver<Out>) {
    while let Some(Out::Line(line)) = rx.recv().await {
        if stdin.write_all(line.as_bytes()).await.is_err()
            || stdin.write_all(b"\n").await.is_err()
            || stdin.flush().await.is_err()
        {
            break;
        }
    }
    // Close (or every sender gone): dropping stdin is the agent's end of input.
}

/// Has the child write itself into the cgroup whose `cgroup.procs` is `procs`, between the fork
/// and the exec: nothing of the agent runs outside it. A write that fails fails the start.
#[cfg(target_os = "linux")]
fn join_cgroup(cmd: &mut Command, procs: &std::path::Path) -> Result<(), AgentError> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(procs.as_os_str().as_bytes())
        .map_err(|_| AgentError::Spawn(std::io::Error::other("a cgroup path with a NUL")))?;
    // SAFETY: open, write and close are async-signal-safe, and the path was made before the
    // fork; nothing else of the parent's memory is touched.
    unsafe {
        cmd.pre_exec(move || {
            let fd = libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC);
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            // "0": the process that writes.
            let wrote = libc::write(fd, b"0".as_ptr().cast(), 1) == 1;
            let err = std::io::Error::last_os_error();
            libc::close(fd);
            if wrote { Ok(()) } else { Err(err) }
        });
    }
    Ok(())
}

/// Kills the process group the agent leads (Unix) or its process tree (Windows).
fn kill_tree(pid: Option<u32>) {
    let Some(pid) = pid else { return };
    #[cfg(unix)]
    {
        // SAFETY: killpg has no memory preconditions. The group is the one the agent was
        // started as the leader of; ESRCH (already gone) is fine.
        unsafe {
            libc::killpg(pid as libc::pid_t, libc::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ACP's `authRequired` by its code and its words, not any error with its code.
    #[test]
    fn only_acps_auth_required_asks_for_a_sign_in() {
        let rpc = |code, message: &str| AgentError::Rpc {
            code,
            message: message.into(),
        };
        assert!(rpc(-32000, "Authentication required").is_auth_required());
        assert!(rpc(-32000, "Authentication required: run /login").is_auth_required());
        assert!(!rpc(-32000, "Claude AI usage limit reached|1767225600").is_auth_required());
        assert!(!rpc(-32603, "Authentication required").is_auth_required());
        assert!(!AgentError::Protocol("Authentication required".into()).is_auth_required());
    }

    /// The exit report waits for the agent's last words on stderr: on a slow machine its reader
    /// may read them only after the process ended (CI's Linux: "Ajan başlamadı" came with no
    /// words under "Ayrıntı"). One that never ends (a grandchild holds the pipe) is cut at
    /// [`DRAIN`].
    #[tokio::test(start_paused = true)]
    async fn the_exit_report_waits_for_the_agents_last_words_on_stderr() {
        let run = |late: bool| async move {
            let (out, _out) = mpsc::unbounded_channel();
            let (ev, mut events) = mpsc::unbounded_channel();
            let shared = Arc::new(Shared::new(out, ev, PermissionPolicy::Ask));
            let (mut agent, pipe) = tokio::io::duplex(64);
            let stderr = tokio::spawn(keep_stderr(pipe, shared.clone()));
            let stdout = tokio::spawn(async {});
            tokio::spawn(async move {
                // sleep-ok: the stderr reader is late on purpose, as on a slow machine
                tokio::time::sleep(Duration::from_millis(100)).await;
                let _ = agent.write_all(b"Error: Cannot find module 'x'\n").await;
                if late {
                    // The pipe stays open (a grandchild kept it).
                    std::future::pending::<()>().await;
                }
            });
            let started = tokio::time::Instant::now();
            report_exit(&shared, Some(1), [stdout, stderr]).await;
            let took = started.elapsed();
            match events.recv().await {
                Some(AgentEvent::Exited { stderr_tail, .. }) => (stderr_tail, took),
                other => panic!("{other:?}"),
            }
        };
        let (tail, took) = run(false).await;
        assert!(tail.contains("Cannot find module"), "{tail:?}");
        assert!(took < DRAIN, "{took:?}");
        let (tail, took) = run(true).await;
        assert!(tail.contains("Cannot find module"), "{tail:?}");
        assert_eq!(
            took, DRAIN,
            "a pipe held open does not hold the report back"
        );
    }

    #[test]
    fn an_agent_can_be_shared_between_tasks() {
        fn shareable<T: Send + Sync + 'static>() {}
        shareable::<Agent>();
        shareable::<AgentEvent>();
    }
}
