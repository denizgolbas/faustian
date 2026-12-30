//! Idle chats go to sleep ([`crate::sleep`] has the rules): once a minute, while any chat's
//! agent is awake, each chat idle for `chats.sleepAfterMinutes` (the limit registry's;
//! [`crate::limits::SLEEP_AFTER`], 0: never) whose rules all hold has its agent stopped. The
//! chat stays as it is, `sleeping` in its row, its session kept: its next message starts the
//! agent again, which takes the session up (`session/load`), as a chat closed and opened again
//! does. A round that cannot list the processes puts no chat to sleep. A chat's CPU is watched
//! from a little before it has been idle long enough (its window, [`sleep::cpu_reason`]). Once it
//! sleeps, what its agent left behind is ended ([`Hub::end_left`]).

use super::*;
use crate::sleep::{self, ChatView, Proc, Scheduled, Server};

/// A minute, in ms: `FAUSTIAN_SLEEP_MINUTE_MS` in tests (a minute's wait made short), else 60 s.
fn minute_ms() -> u64 {
    std::env::var("FAUSTIAN_SLEEP_MINUTE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|ms| *ms > 0)
        .unwrap_or(60_000)
}

/// How often the rule looks, in ms: once a minute; `FAUSTIAN_SLEEP_TICK_MS` in a test that runs
/// its rounds itself (`test.sleepRound`) and wants no other round in between.
fn tick_ms() -> u64 {
    std::env::var("FAUSTIAN_SLEEP_TICK_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|ms| *ms > 0)
        .unwrap_or_else(minute_ms)
}

/// Keeps `update` of tool call `id` when it is (or was) a call of one of the
/// [`sleep::SCHEDULERS`]: its raw input and output, when it was done, and whether it failed.
pub(super) fn scheduled_call(s: &mut Session, id: &str, update: &Value) {
    let name = update["name"]
        .as_str()
        .or_else(|| update["_meta"]["claudeCode"]["toolName"].as_str())
        .filter(|n| !n.is_empty());
    let known = s.scheduled.contains_key(id);
    if !known && !name.is_some_and(|n| sleep::SCHEDULERS.contains(&n)) {
        return;
    }
    let now = crate::chats::now_ms() as i64;
    let c = s
        .scheduled
        .entry(id.to_string())
        .or_insert_with(|| Scheduled {
            at: now,
            ..Scheduled::default()
        });
    if let Some(n) = name {
        c.name = n.to_string();
    }
    if update["rawInput"].is_object() {
        c.input = update["rawInput"].clone();
    }
    if !update["rawOutput"].is_null() {
        c.output = update["rawOutput"].clone();
    } else if let Some(text) = update["content"].as_array().map(|all| {
        all.iter()
            .filter_map(|b| b["content"]["text"].as_str())
            .collect::<String>()
    }) && !text.is_empty()
    {
        c.output = json!(text);
    }
    match update["status"].as_str() {
        Some("completed") => c.at = now,
        Some("failed") => c.failed = true,
        _ => {}
    }
}

/// Notes a turn the agent began on its own: what it says while none of the hub's prompts runs
/// (a wakeup or a cron job firing never goes through `session/prompt`).
pub(super) fn self_turn(s: &mut Session, ev: &AgentEvent) {
    let said = matches!(
        ev,
        AgentEvent::Text { .. }
            | AgentEvent::Thought { .. }
            | AgentEvent::ToolCall { .. }
            | AgentEvent::ToolCallUpdate { .. }
    );
    if !said || s.busy || s.agent.is_none() {
        return;
    }
    let now = crate::chats::now_ms() as i64;
    let quiet = s
        .self_turn_at
        .is_none_or(|at| now - at >= sleep::SELF_TURN_QUIET_MS);
    if quiet {
        s.self_turn_started_at = Some(now);
    }
    s.self_turn_at = Some(now);
}

/// What the rules read of a chat (its items, its session, the team's waiting calls).
pub(super) fn view<'a>(e: &'a Entry, scheduled: &'a [Scheduled], awaited: bool) -> ChatView<'a> {
    ChatView {
        state: e.chat.state.as_str(),
        items: &e.chat.items,
        queued: e.session.queue.len(),
        asking: !e.session.perms.is_empty(),
        awaited,
        self_turn_at: e.session.self_turn_at,
        self_turn_started_at: e.session.self_turn_started_at,
        scheduled,
    }
}

/// How long after its agent stopped what it left behind is looked for: 3 s of a minute (v2's).
fn left_wait() -> Duration {
    Duration::from_millis(minute_ms() / 20)
}

/// How long a process left behind has to end once asked, before it is made to: 5 s of a minute,
/// at least 100 ms.
fn left_grace() -> Duration {
    Duration::from_millis((minute_ms() / 12).max(100))
}

/// Asks process `pid` to end (SIGTERM; on Windows `taskkill` without `/F`, which asks).
fn ask_to_end(pid: u32) {
    #[cfg(unix)]
    // SAFETY: kill has no memory preconditions; ESRCH (already gone) is fine.
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
    #[cfg(windows)]
    taskkill(pid, false);
}

/// Makes process `pid` end (SIGKILL; on Windows `taskkill /F`). Only that process: what it
/// started is listed and judged by itself.
fn force_end(pid: u32) {
    #[cfg(unix)]
    // SAFETY: as in `ask_to_end`.
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGKILL);
    }
    #[cfg(windows)]
    taskkill(pid, true);
}

#[cfg(windows)]
fn taskkill(pid: u32, force: bool) {
    use std::os::windows::process::CommandExt;
    let pid = pid.to_string();
    let mut args = vec!["/PID", pid.as_str()];
    if force {
        args.push("/F");
    }
    let _ = std::process::Command::new("taskkill")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status();
}

/// Of `left`, those that still run as the same processes now.
async fn still_running(left: &[Proc]) -> Vec<Proc> {
    let now = tokio::task::spawn_blocking(processes)
        .await
        .unwrap_or_default();
    left.iter()
        .filter(|p| now.iter().any(|q| sleep::same_process(q, p)))
        .cloned()
        .collect()
}

/// The processes running now, as the rules read them.
fn processes() -> Vec<Proc> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::Always)
            .with_cpu(),
    );
    sys.processes()
        .values()
        // Linux lists a process's threads as processes under it: they are the process itself.
        .filter(|p| p.thread_kind().is_none())
        .map(|p| Proc {
            pid: p.pid().as_u32(),
            ppid: p.parent().map_or(0, |pp| pp.as_u32()),
            comm: p.exe().map_or_else(
                || p.name().to_string_lossy().into_owned(),
                |e| e.to_string_lossy().into_owned(),
            ),
            command: p
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" "),
            started: Some(p.start_time()),
            cpu_ms: Some(p.accumulated_cpu_time()),
        })
        .collect()
}

/// A chat that may sleep once its processes say so.
struct Candidate {
    key: String,
    agent: Arc<Agent>,
    pid: u32,
    account: String,
    folder: String,
    given: Vec<Value>,
}

impl Hub {
    /// Starts the sleep round (once a minute) when it does not run; it ends by itself once no
    /// chat's agent is awake, so an idle hub has no timer of it.
    pub(super) fn sleeper_kick(self: &Arc<Self>) {
        if self.sleeper_on.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(tick_ms())).await;
                let Some(hub) = me.upgrade() else {
                    return;
                };
                if !hub.any_awake() {
                    hub.sleeper_on.store(false, Ordering::SeqCst);
                    // An agent that started meanwhile kicked a round that saw this one on.
                    if !hub.any_awake() || hub.sleeper_on.swap(true, Ordering::SeqCst) {
                        return;
                    }
                }
                hub.mcp_due_all();
                hub.sleep_round(false).await;
            }
        });
    }

    /// When `key` last had something happen (ms); a chat gone is as if just now.
    fn last_activity(&self, key: &str) -> i64 {
        self.chats.lock().unwrap().get(key).map_or_else(
            || crate::chats::now_ms() as i64,
            |e| e.chat.last_activity as i64,
        )
    }

    fn any_awake(&self) -> bool {
        self.chats
            .lock()
            .unwrap()
            .values()
            .any(|e| e.session.agent.is_some())
    }

    /// One round: each chat idle long enough whose rules hold sleeps. What it found of each chat
    /// with an agent awake, by key: `slept`, or why it stays awake (v2's reason keys: `recent`,
    /// `agent`, `state`, `permission`, `toolCall`, `scheduled`…, `noCheck`, `background`,
    /// `mcpChild`, `measuring`, `cpu`); `test.sleepRound` gives it.
    /// `blind` (a test's): as if the process tree could not be read.
    pub(super) async fn sleep_round(self: &Arc<Self>, blind: bool) -> Map<String, Value> {
        let mut seen = Map::new();
        let after = crate::limits::sleep_after(&*self.limits.lock().unwrap()).unwrap_or_else(|e| {
            (self.say)("limits.unread", json!({"error": e.to_string()}));
            crate::limits::SLEEP_AFTER.default.unwrap_or(0) as u64
        });
        if after == 0 {
            return seen;
        }
        let after_ms = (after * minute_ms()) as i64;
        let window_ms = sleep::cpu_window_ms(minute_ms() as i64);
        // The window opens a little (a quarter of a minute) before the chat is idle long enough.
        let opens_ms = after_ms - window_ms - minute_ms() as i64 / 4;
        let cpu_limit = crate::limits::sleep_cpu_limit(&*self.limits.lock().unwrap())
            .unwrap_or_else(|e| {
                (self.say)("limits.unread", json!({"error": e.to_string()}));
                crate::limits::SLEEP_CPU.default.unwrap_or(2) as u64
            });
        let now = crate::chats::now_ms() as i64;
        let candidates: Vec<Candidate> = {
            let chats = self.chats.lock().unwrap();
            let team = self.team.lock().unwrap();
            chats
                .values()
                .filter(|e| !e.chat.closed && !e.chat.asleep)
                .filter_map(|e| {
                    let agent = e.session.agent.clone()?;
                    let mut awake = |why: &str| {
                        seen.insert(e.chat.key.clone(), json!(why));
                        None
                    };
                    // Only an agent that takes a session up again may be stopped.
                    if e.session.session_id.is_none() || !agent.can_load_session() {
                        return awake("agent");
                    }
                    let scheduled: Vec<Scheduled> = e.session.scheduled.values().cloned().collect();
                    let v = view(e, &scheduled, team.awaited(&e.chat.key));
                    if let Some(w) = sleep::chat_reason(&v, now) {
                        return awake(w.key);
                    }
                    if now - (e.chat.last_activity as i64) < opens_ms {
                        return awake("recent");
                    }
                    let Some(pid) = agent.pid() else {
                        return awake("noCheck");
                    };
                    Some(Candidate {
                        key: e.chat.key.clone(),
                        pid,
                        agent,
                        account: e.chat.account.clone(),
                        folder: e.chat.folder.clone(),
                        given: e.session.mcp_given.clone(),
                    })
                })
                .collect()
        };
        // A window is kept only for a chat this round measures; any other's ends.
        let mut was = std::mem::take(&mut *self.sleep_samples.lock().unwrap());
        if candidates.is_empty() {
            return seen;
        }
        let root = self.root.clone();
        let found = tokio::task::spawn_blocking(move || {
            // Not read: no agent is found in it, so none sleeps.
            let procs = if blind { Vec::new() } else { processes() };
            candidates
                .into_iter()
                .map(|c| {
                    let read = |p: PathBuf| {
                        std::fs::read(p)
                            .ok()
                            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                            .unwrap_or(Value::Null)
                    };
                    let claude = read(agent::account_dir(&root, &c.account).join(".claude.json"));
                    let mcp = read(Path::new(&c.folder).join(".mcp.json"));
                    let mut servers: Vec<Server> = sleep::acp_servers(&c.given);
                    servers.extend(sleep::claude_own_servers(&claude, &mcp, &c.folder));
                    let tree =
                        sleep::tree_check(c.pid, &procs, Some("claude"), &servers, cfg!(windows));
                    // What it may leave behind: its tree as seen now, but the agent itself.
                    let left: Vec<Proc> = procs
                        .iter()
                        .filter(|p| p.pid != c.pid && tree.pids.contains(&p.pid))
                        .cloned()
                        .collect();
                    (c, tree, left)
                })
                .collect::<Vec<_>>()
        })
        .await;
        let Ok(found) = found else {
            return seen;
        };
        for (c, tree, left) in found {
            if !tree.found {
                seen.insert(c.key, json!("noCheck"));
                continue;
            }
            if let Some(s) = &tree.stranger {
                let why = if tree.by.is_empty() {
                    "background"
                } else {
                    "mcpChild"
                };
                // Said each round: what keeps it awake, by name (no logging, every minute).
                seen.insert(c.key, json!({"why": why, "what": sleep::shown_name(s)}));
                continue;
            }
            let (why, keep) = sleep::cpu_reason(
                was.remove(&c.key),
                c.pid,
                tree.cpu_ms,
                crate::chats::now_ms() as i64,
                window_ms,
                cpu_limit,
            );
            if let Some(sample) = keep {
                self.sleep_samples
                    .lock()
                    .unwrap()
                    .insert(c.key.clone(), sample);
            }
            match why {
                Some(w) if w.key == "cpu" => {
                    seen.insert(c.key, json!({"why": "cpu", "percent": w.arg}));
                    continue;
                }
                Some(w) => {
                    seen.insert(c.key, json!(w.key));
                    continue;
                }
                None => {}
            }
            if (crate::chats::now_ms() as i64) - self.last_activity(&c.key) < after_ms {
                seen.insert(c.key, json!("recent"));
                continue;
            }
            let slept = self.put_to_sleep(&c.key, &c.agent, after_ms, tree.pids.len(), left);
            seen.insert(c.key, json!(if slept { "slept" } else { "changed" }));
        }
        seen
    }

    /// `key`'s agent stops and the chat sleeps, if it is still the same agent, idle as long, and
    /// its rules still hold (anything may have changed while the processes were listed).
    fn put_to_sleep(
        &self,
        key: &str,
        was: &Arc<Agent>,
        after_ms: i64,
        processes: usize,
        left: Vec<Proc>,
    ) -> bool {
        let now = crate::chats::now_ms() as i64;
        let mut chats = self.chats.lock().unwrap();
        let awaited = self.team.lock().unwrap().awaited(key);
        let Some(e) = chats.get_mut(key) else {
            return false;
        };
        let same = e
            .session
            .agent
            .as_ref()
            .is_some_and(|a| Arc::ptr_eq(a, was));
        let scheduled: Vec<Scheduled> = e.session.scheduled.values().cloned().collect();
        let still = sleep::chat_reason(&view(e, &scheduled, awaited), now).is_none();
        if !same || !still || now - (e.chat.last_activity as i64) < after_ms || e.chat.closed {
            return false;
        }
        let idle_min = (now - e.chat.last_activity as i64) / 60_000;
        let agent = e.session.agent.take();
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
        // Its settings come back on its next agent.
        e.chat.keep_settings();
        e.chat.close_open();
        e.chat.options.clear();
        e.chat.commands.clear();
        e.chat.can_steer = false;
        e.chat.set_state("idle");
        e.chat.fall_asleep();
        e.chat.keep();
        self.events.lock().unwrap().list(Self::summaries(&chats));
        drop(chats);
        (self.say)(
            "chat.sleeps",
            json!({"chat": key, "processes": processes, "idleMin": idle_min}),
        );
        if let Some(a) = agent {
            let say = self.say.clone();
            tokio::spawn(async move {
                a.shutdown_with(Duration::from_secs(1)).await;
                Self::end_left(left, say).await;
            });
        }
        true
    }

    /// Ends what a sleeping chat's agent left behind (v2's): a moment after the agent stopped,
    /// each process of `left` (its tree as the check saw it) that still runs as the same process
    /// is asked to end, and made to if it has not within [`left_grace`]. Nothing else is
    /// touched: not a process outside that tree, nor one that only looks the same (by name or
    /// command line). Said by its id and why, never its command line.
    async fn end_left(left: Vec<Proc>, say: Say) {
        if left.is_empty() {
            return;
        }
        tokio::time::sleep(left_wait()).await;
        let asked = still_running(&left).await;
        for p in &asked {
            ask_to_end(p.pid);
            say(
                "sleep.leftover",
                json!({"pid": p.pid, "reason": "left behind by a sleeping chat's agent"}),
            );
        }
        if asked.is_empty() {
            return;
        }
        let until = tokio::time::Instant::now() + left_grace();
        let mut stay = asked;
        while !stay.is_empty() && tokio::time::Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(50)).await;
            stay = still_running(&stay).await;
        }
        for p in still_running(&stay).await {
            force_end(p.pid);
            say(
                "sleep.leftover",
                json!({"pid": p.pid, "reason": "did not end when asked"}),
            );
        }
    }
}
