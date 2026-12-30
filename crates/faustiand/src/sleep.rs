//! When an idle chat may go to sleep (v2's `sleep.js`): after `chats.sleepAfterMinutes` of
//! nothing happening ([`crate::limits::SLEEP_AFTER`]), a chat's agent (the adapter, Claude Code
//! and its MCP servers) is stopped and the chat stays as it is; its next message wakes it with the
//! agent's own `session/load` (`Hub::sleep_round`, in `hub/sleeper.rs`).
//!
//! A chat sleeps only when nothing of its agent's could still be at work. Every rule must hold,
//! and one that cannot be checked keeps it awake:
//! - the chat ([`chat_reason`]): idle, something said in it already, no question for the user
//!   waiting (a permission, a sign-in, a card), nothing queued, no tool call pending or running,
//!   no subagent at work, no compaction running, no turn the agent began on its own in the last
//!   minutes, nothing it scheduled inside itself ([`scheduled_work`]: a wakeup, a cron job, a
//!   watch), no agent waiting for its answer;
//! - its processes ([`tree_check`]): nothing under the agent but itself and the MCP servers it
//!   runs, each known by its exact program and arguments ([`is_server`]; a shell never is one).
//!   A background shell, a dev server, a test run, or anything an MCP server started keeps it
//!   awake.
//!
//! - its CPU ([`cpu_reason`]): over a window of 50 s (of a minute) opened just before the chat
//!   has been idle long enough, the agent's processes together use at most
//!   `chats.sleepCpuLimit` percent of one core ([`crate::limits::SLEEP_CPU`], 2 by default).
//!   Work that keeps a process busy without any of the above to show for it keeps it awake.
//!
//! Once it sleeps, what its agent leaves behind (a process of its tree that left the agent's
//! process group, as an MCP server may) is ended: only the processes the check saw in the
//! agent's tree, each still the same process ([`same_process`]: its id, program and start
//! time), asked first and forced only if it does not end (`Hub::end_left`, in `hub/sleeper.rs`).
//!
//! Not yet here (v2 has them): the rules for a chat followed live or running a job.

use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Why a chat stays awake: v2's reason key and, for some, what it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Why {
    pub key: &'static str,
    pub arg: Option<String>,
}

fn why(key: &'static str) -> Option<Why> {
    Some(Why { key, arg: None })
}

fn why_of(key: &'static str, arg: impl Into<String>) -> Option<Why> {
    Some(Why {
        key,
        arg: Some(arg.into()),
    })
}

/// How long after the last update of a turn the agent began on its own the chat counts as busy.
pub const SELF_TURN_QUIET_MS: i64 = 10 * 60 * 1000;
/// How long after its due time a scheduled wakeup still keeps the chat awake.
pub const DUE_MARGIN_MS: i64 = 5 * 60 * 1000;
/// Claude Code's tools that leave work inside the agent's own process: timers, crons, watches.
pub const SCHEDULERS: [&str; 5] = [
    "ScheduleWakeup",
    "CronCreate",
    "CronDelete",
    "Monitor",
    "TaskStop",
];

/// A call of one of the [`SCHEDULERS`], as the agent said it: its raw input and output.
#[derive(Debug, Clone, Default)]
pub struct Scheduled {
    pub name: String,
    pub input: Value,
    pub output: Value,
    /// When it was done (or asked, while not done yet), ms.
    pub at: i64,
    pub failed: bool,
}

/// What the rules read of a chat.
#[derive(Debug, Clone, Default)]
pub struct ChatView<'a> {
    pub state: &'a str,
    pub items: &'a [Value],
    /// Messages waiting to go.
    pub queued: usize,
    /// A question of the agent's waiting for the user's answer (a permission, a card).
    pub asking: bool,
    /// Another agent waits for this chat's answer.
    pub awaited: bool,
    /// The last update of a turn the agent began on its own, and when that turn began (ms).
    pub self_turn_at: Option<i64>,
    pub self_turn_started_at: Option<i64>,
    pub scheduled: &'a [Scheduled],
}

/// The reason, from the chat itself, that it must stay awake; `None` when there is none.
pub fn chat_reason(c: &ChatView, now: i64) -> Option<Why> {
    if c.state != "idle" {
        return why_of("state", c.state);
    }
    // An agent keeps a chat to take up only once something was said in it.
    if !c.items.iter().any(|i| i["kind"] == "user") {
        return why("empty");
    }
    work_reason(c, now)
}

/// The reason its agent is not at rest: [`chat_reason`]'s, but for an empty chat (no work of
/// it is lost when its agent stops and takes up its session again at once: a chat's MCP
/// servers changed, 98k3ly). `None` when it is at rest.
pub fn work_reason(c: &ChatView, now: i64) -> Option<Why> {
    if c.state != "idle" {
        return why_of("state", c.state);
    }
    let waits = |i: &Value| {
        (i["kind"] == "permission" && i["decision"].is_null() && i["state"] != "cancelled")
            || i["state"] == "ask"
    };
    if c.asking || c.items.iter().any(waits) {
        return why("permission");
    }
    if c.queued > 0 {
        return why("queued");
    }
    let live = |t: &Value| matches!(t["status"].as_str(), Some("pending" | "in_progress"));
    for i in c.items {
        match i["kind"].as_str() {
            Some("tool") if live(i) => return why("toolCall"),
            Some("subagent")
                if i["state"] == "running"
                    || i["tools"].as_array().is_some_and(|t| t.iter().any(live)) =>
            {
                return why("subagent");
            }
            Some("compaction") if i["status"] == "in_progress" => return why("compaction"),
            _ => {}
        }
    }
    // A turn the agent began on its own (a wakeup or a cron job firing) never goes through
    // session/prompt: the chat stays idle while the agent works.
    if c.self_turn_at
        .is_some_and(|at| now - at < SELF_TURN_QUIET_MS)
    {
        return why("selfTurn");
    }
    if let Some(what) = scheduled_work(c.scheduled, now, c.self_turn_started_at) {
        return why_of("scheduled", what);
    }
    if c.awaited {
        return why("awaited");
    }
    None
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// A tool's output as an object: the object it gave, or its text parsed as one.
fn object_of(v: &Value) -> Value {
    match v {
        Value::Object(_) => v.clone(),
        Value::String(s) => serde_json::from_str::<Value>(s)
            .ok()
            .filter(Value::is_object)
            .unwrap_or(Value::Null),
        Value::Array(a) => {
            let text: String = a.iter().filter_map(|b| b["text"].as_str()).collect();
            serde_json::from_str::<Value>(&text)
                .ok()
                .filter(Value::is_object)
                .unwrap_or(Value::Null)
        }
        _ => Value::Null,
    }
}

/// What Claude Code still has scheduled inside its own process ("wakeup", "cron", "watch"), as
/// its calls of the [`SCHEDULERS`] say; `None` when nothing is. Those live as timers in the agent,
/// with no process of their own: stopping it would end them unseen. What cannot be told for sure
/// counts as still scheduled.
/// - A wakeup: until its time (from the result, else the delay asked for, 60 s to an hour) and a
///   margin; with neither, until a turn the agent began on its own came after it. `stop` ends the
///   wakeups.
/// - A cron job: until a CronDelete of its id; a one-off job until it fired. A delete whose id
///   matches no known job ends the oldest job whose id is unknown.
/// - A watch (Monitor): until its timeout (at most 30 minutes); a persistent one for good.
pub fn scheduled_work(
    calls: &[Scheduled],
    now: i64,
    self_turn_started_at: Option<i64>,
) -> Option<&'static str> {
    struct Cron {
        at: i64,
        id: String,
        text: String,
        once: bool,
        due: i64,
    }
    let mut wakeups: Vec<(i64, i64)> = Vec::new();
    let mut crons: Vec<Cron> = Vec::new();
    let mut watches: Vec<(String, i64)> = Vec::new();
    let mut calls: Vec<&Scheduled> = calls.iter().collect();
    calls.sort_by_key(|c| c.at);
    for c in calls {
        if c.failed {
            continue;
        }
        let input = &c.input;
        let out = object_of(&c.output);
        let at = c.at;
        match c.name.as_str() {
            "ScheduleWakeup" => {
                if input["stop"] == true || out["stopped"] == true {
                    wakeups.clear();
                    continue;
                }
                let delay =
                    num(&out["clampedDelaySeconds"]).or_else(|| num(&input["delaySeconds"]));
                let due = num(&out["scheduledFor"])
                    .map(|d| d as i64)
                    .filter(|d| *d > 0)
                    .or_else(|| {
                        delay
                            .filter(|d| d.is_finite() && *d > 0.0)
                            .map(|d| at + (d.clamp(60.0, 3600.0) * 1000.0) as i64)
                    })
                    .unwrap_or(0);
                wakeups.push((at, due));
            }
            "CronCreate" => {
                let once = input["recurring"] == false || out["recurring"] == false;
                crons.push(Cron {
                    at,
                    id: out["id"].as_str().unwrap_or("").to_string(),
                    text: format!("{} {}", c.output, out),
                    once,
                    due: if once {
                        num(&out["nextFireAt"]).map_or(0, |d| d as i64)
                    } else {
                        0
                    },
                });
            }
            "CronDelete" => {
                let id = input["id"]
                    .as_str()
                    .or_else(|| out["id"].as_str())
                    .unwrap_or("")
                    .to_string();
                let mut n = if id.is_empty() {
                    None
                } else {
                    crons.iter().position(|c| {
                        if c.id.is_empty() {
                            c.text.contains(&id)
                        } else {
                            c.id == id
                        }
                    })
                };
                if n.is_none() {
                    n = crons.iter().position(|c| c.id.is_empty());
                }
                if let Some(n) = n {
                    crons.remove(n);
                }
                if out["endedLoopWakeup"] == true {
                    wakeups.clear();
                }
            }
            "Monitor" => {
                let ms = num(&input["timeout_ms"])
                    .filter(|m| *m > 0.0)
                    .unwrap_or(300_000.0)
                    .min(1_800_000.0) as i64;
                let forever = input["persistent"] == true || out["persistent"] == true;
                watches.push((
                    out["taskId"].as_str().unwrap_or("").to_string(),
                    if forever {
                        i64::MAX
                    } else {
                        at + ms + DUE_MARGIN_MS
                    },
                ));
            }
            "TaskStop" => {
                let id = ["task_id", "taskId", "id"]
                    .iter()
                    .find_map(|k| input[*k].as_str())
                    .unwrap_or("");
                if let Some(n) = watches.iter().position(|(w, _)| !id.is_empty() && w == id) {
                    watches.remove(n);
                }
            }
            _ => {}
        }
    }
    // One with no known time has fired once the agent began a turn on its own after it.
    let fired_since = |at: i64| self_turn_started_at.is_some_and(|s| s > at);
    if wakeups.iter().any(|&(at, due)| {
        if due > 0 {
            now < due + DUE_MARGIN_MS
        } else {
            !fired_since(at)
        }
    }) {
        return Some("wakeup");
    }
    if crons.iter().any(|c| {
        !c.once
            || if c.due > 0 {
                now < c.due + DUE_MARGIN_MS
            } else {
                !fired_since(c.at)
            }
    }) {
        return Some("cron");
    }
    if watches.iter().any(|&(_, until)| now < until) {
        return Some("watch");
    }
    None
}

/// A process as the rules see it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    /// Its program: the executable's path, else its name.
    pub comm: String,
    /// Its command line.
    pub command: String,
    /// When it started (s), when known.
    pub started: Option<u64>,
    /// The CPU time it used so far (ms of one core), when known.
    pub cpu_ms: Option<u64>,
}

/// An MCP server as the agent starts it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Server {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
}

/// Programs that start a script given as their first argument.
const INTERPRETERS: [&str; 7] = ["node", "python", "python3", "bun", "deno", "ruby", "perl"];
/// Programs that fetch and start a package's program: what they start is still the server.
const PACKAGE_RUNNERS: [&str; 8] = ["npx", "npm", "pnpm", "yarn", "bunx", "uvx", "uv", "pipx"];
/// Never taken for an MCP server, whatever they run.
const SHELLS: [&str; 9] = [
    "sh",
    "bash",
    "zsh",
    "dash",
    "ksh",
    "fish",
    "cmd",
    "powershell",
    "pwsh",
];
/// Programs that start another's program: their name alone says nothing.
const LAUNCHERS: [&str; 22] = [
    "node",
    "npx",
    "npm",
    "bun",
    "bunx",
    "deno",
    "python",
    "python3",
    "uv",
    "uvx",
    "pipx",
    "docker",
    "podman",
    "cmd",
    "sh",
    "bash",
    "zsh",
    "pwsh",
    "powershell",
    "java",
    "go",
    "ruby",
];

fn slashes(s: &str) -> String {
    s.replace('\\', "/")
}

/// A program's name: its file name, lower case, without `.exe`, `.cmd`, `.bat`, `.js`…
fn base(p: &str) -> String {
    let s = slashes(p);
    let name = s.rsplit('/').next().unwrap_or("").to_lowercase();
    for ext in [".exe", ".cmd", ".bat", ".js", ".mjs", ".cjs"] {
        if let Some(n) = name.strip_suffix(ext) {
            return n.to_string();
        }
    }
    name
}

/// A process's program and the rest of its command line: the program is the executable's path
/// when the line starts with it (it may hold spaces), else the line's first word. Quotes go.
fn split_process(p: &Proc) -> (String, String) {
    let line = slashes(&p.command).replace('"', "").trim().to_string();
    let exe = slashes(&p.comm).replace('"', "").trim().to_string();
    if !exe.is_empty() && (line == exe || line.starts_with(&format!("{exe} "))) {
        return (exe.clone(), line[exe.len()..].trim().to_string());
    }
    match line.split_once(char::is_whitespace) {
        Some((first, rest)) => (first.to_string(), rest.trim().to_string()),
        None if !line.is_empty() => (line, String::new()),
        None => (exe, String::new()),
    }
}

fn first_word(s: &str) -> (&str, &str) {
    match s.split_once(char::is_whitespace) {
        Some((a, b)) => (a, b.trim()),
        None => (s, ""),
    }
}

/// Whether a process is the MCP server `server`, as the agent starts it: its program with exactly
/// its arguments (all of them, in order, nothing more); a script server run by its interpreter;
/// a package's program run from the folder a runner put it in; or an npx server, which npm shows
/// as `npm exec <package> …`. A shell never is.
pub fn is_server(p: &Proc, server: &Server) -> bool {
    if server.command.is_empty() {
        return false;
    }
    let (exe, rest) = split_process(p);
    let name = base(&server.command);
    if name.is_empty() || SHELLS.contains(&name.as_str()) || SHELLS.contains(&base(&exe).as_str()) {
        return false;
    }
    let args: Vec<String> = server
        .args
        .iter()
        .map(|a| slashes(a).replace('"', ""))
        .collect();
    let want = args.join(" ");
    if base(&exe) == name && rest == want {
        return true;
    }
    let interpreted = INTERPRETERS.contains(&base(&exe).as_str());
    if interpreted {
        let (script, more) = first_word(&rest);
        if (base(script) == name || base(script) == format!("{name}-cli")) && more == want {
            return true;
        }
    }
    if PACKAGE_RUNNERS.contains(&name.as_str()) && interpreted {
        let i = args.iter().position(|a| !a.starts_with('-'));
        if let Some(i) = i {
            let (script, more) = first_word(&rest);
            if script.contains(&format!("{}/node_modules/", args[i]))
                && more == args[i + 1..].join(" ")
            {
                return true;
            }
        }
    }
    if name == "npx" || (name == "npm" && args.first().is_some_and(|a| a == "exec")) {
        let own = ["-y", "--yes", "-q", "--quiet", "exec"];
        let i = args
            .iter()
            .take_while(|a| own.contains(&a.as_str()))
            .count();
        let line = format!("{exe} {rest}");
        if line.trim() == format!("npm exec {}", args[i..].join(" ")).trim() {
            return true;
        }
    }
    false
}

/// Whether a process only starts a server's real program (npx, uvx, npm exec…).
fn runs_package(p: &Proc) -> bool {
    let (exe, rest) = split_process(p);
    let line = slashes(&p.command).replace('"', "");
    if PACKAGE_RUNNERS.contains(&base(&exe).as_str()) || line.starts_with("npm exec ") {
        return true;
    }
    let script = base(first_word(&rest).0);
    let script = script.strip_suffix("-cli").unwrap_or(&script);
    INTERPRETERS.contains(&base(&exe).as_str()) && PACKAGE_RUNNERS.contains(&script)
}

/// A process's name for the user: its program, and for a launcher the script or package it runs.
pub fn shown_name(p: &Proc) -> String {
    let name = base(&p.comm);
    let name = if name.is_empty() {
        "?".to_string()
    } else {
        name
    };
    if !LAUNCHERS.contains(&name.as_str()) {
        return name;
    }
    let what = p
        .command
        .split_whitespace()
        .skip(1)
        .filter(|w| !w.starts_with('-'))
        .find(|w| !matches!(*w, "exec" | "run" | "x"));
    match what {
        Some(w) => format!("{name} {}", base(w)),
        None => name,
    }
}

/// Whether two listings show the same process: the same id, program and start time (within two
/// seconds, as v2's `sameProcess` takes it: a listing may round it). A process whose start time
/// is not known is never taken for the same: its id may have been given to another since.
pub fn same_process(a: &Proc, b: &Proc) -> bool {
    a.pid == b.pid
        && a.comm == b.comm
        && matches!((a.started, b.started), (Some(x), Some(y)) if x.abs_diff(y) <= 2)
}

/// How long the agent's CPU use is watched before it may sleep: 50 s of a minute (v2's
/// `CPU_WINDOW_MS`), `minute_ms` being a minute.
pub fn cpu_window_ms(minute_ms: i64) -> i64 {
    minute_ms * 5 / 6
}

/// Where a chat's CPU window began: its agent's process, its tree's CPU time then, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub pid: u32,
    pub cpu_ms: u64,
    pub at: i64,
}

/// The CPU rule of a chat whose agent `pid` has used `cpu_ms` so far (its whole tree), `was` the
/// window it has open: why it stays awake, and the window to keep. A new agent, or the first
/// look, opens a window (`measuring`); one not yet `window_ms` long goes on (`measuring`);
/// over `limit` percent of one core across it is `cpu` (with the percent, rounded) and a new
/// window opens; at most `limit` lets it sleep (no window kept). A CPU time that cannot be read
/// keeps it awake (`noCheck`).
pub fn cpu_reason(
    was: Option<Sample>,
    pid: u32,
    cpu_ms: Option<u64>,
    now: i64,
    window_ms: i64,
    limit: u64,
) -> (Option<Why>, Option<Sample>) {
    let Some(cpu_ms) = cpu_ms else {
        return (why("noCheck"), None);
    };
    let fresh = Sample {
        pid,
        cpu_ms,
        at: now,
    };
    let Some(was) = was.filter(|w| w.pid == pid && w.cpu_ms <= cpu_ms) else {
        return (why("measuring"), Some(fresh));
    };
    let span = now - was.at;
    if span <= 0 || span < window_ms {
        return (why("measuring"), Some(was));
    }
    let percent = (cpu_ms - was.cpu_ms) as f64 * 100.0 / span as f64;
    if percent > limit as f64 {
        return (
            why_of("cpu", (percent.round() as u64).to_string()),
            Some(fresh),
        );
    }
    (None, None)
}

/// What runs under a chat's agent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tree {
    /// The agent's process is in the list.
    pub found: bool,
    /// The first process that is neither the agent nor one of its MCP servers.
    pub stranger: Option<Proc>,
    /// The name of the MCP server that started the stranger, when one did.
    pub by: String,
    pub pids: Vec<u32>,
    /// The CPU time of all of them so far (ms of one core); `None` when one's is not known.
    pub cpu_ms: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Agent,
    Run,
    Mcp,
    Stranger,
}

/// What runs under `root` (the process Faustian started: the adapter, or the agent itself):
/// whether anything there is neither the agent (`agent`: the agent program's path or name, when
/// an adapter starts it) nor one of the MCP `servers` it was given. An MCP server is only its own
/// program (with the npx, bunx or uvx steps that start it): whatever a server starts in turn is
/// work. `reused_ids` (Windows): a child older than its parent is a process whose dead parent had
/// the same id, not its child, and is left out.
pub fn tree_check(
    root: u32,
    procs: &[Proc],
    agent: Option<&str>,
    servers: &[Server],
    reused_ids: bool,
) -> Tree {
    let by_pid: HashMap<u32, &Proc> = procs.iter().map(|p| (p.pid, p)).collect();
    let Some(&top) = by_pid.get(&root) else {
        return Tree::default();
    };
    let mut children: HashMap<u32, Vec<&Proc>> = HashMap::new();
    for p in procs {
        if p.pid != p.ppid {
            children.entry(p.ppid).or_default().push(p);
        }
    }
    let agent_name = agent.map(base).filter(|a| !a.is_empty());
    let mut tree = Tree {
        found: true,
        cpu_ms: Some(0),
        ..Tree::default()
    };
    let mut stack: Vec<(&Proc, Role, Option<&Server>)> = vec![(top, Role::Agent, None)];
    let mut seen = HashSet::new();
    while let Some((p, role, server)) = stack.pop() {
        if !seen.insert(p.pid) {
            continue;
        }
        tree.pids.push(p.pid);
        tree.cpu_ms = tree.cpu_ms.zip(p.cpu_ms).map(|(all, one)| all + one);
        let mut kids = children.get(&p.pid).cloned().unwrap_or_default();
        kids.sort_by_key(|c| c.pid);
        for c in kids {
            if reused_ids
                && let (Some(cs), Some(ps)) = (c.started, p.started)
                && cs < ps
            {
                continue;
            }
            // On Windows each console program gets a console host as its child: part of it.
            if base(&c.comm) == "conhost" && role != Role::Stranger {
                stack.push((c, role, server));
                continue;
            }
            let mut odd = |by: Option<&Server>| {
                if tree.stranger.is_none() {
                    tree.stranger = Some(c.clone());
                    tree.by = by.map_or_else(String::new, |s| {
                        if s.name.is_empty() {
                            base(&s.command)
                        } else {
                            s.name.clone()
                        }
                    });
                }
                Role::Stranger
            };
            let (next, of) = match role {
                Role::Agent => {
                    let is_agent = std::ptr::eq(p, top)
                        && agent_name.as_ref().is_some_and(|a| {
                            base(&c.comm) == *a
                                || agent.is_some_and(|full| {
                                    slashes(&c.command).contains(&slashes(full))
                                })
                        });
                    if is_agent {
                        (Role::Agent, None)
                    } else if let Some(s) = servers.iter().find(|s| is_server(c, s)) {
                        (
                            if runs_package(c) {
                                Role::Run
                            } else {
                                Role::Mcp
                            },
                            Some(s),
                        )
                    } else {
                        (odd(None), None)
                    }
                }
                Role::Run => {
                    let shell = SHELLS.contains(&base(&split_process(c).0).as_str());
                    (
                        if shell || runs_package(c) {
                            Role::Run
                        } else {
                            Role::Mcp
                        },
                        server,
                    )
                }
                Role::Mcp => (odd(server), server),
                Role::Stranger => (Role::Stranger, server),
            };
            stack.push((c, next, of));
        }
    }
    tree
}

/// The MCP servers Claude Code starts by itself for an account in a folder: from the account's
/// `.claude.json` (all projects', and this folder's) and the folder's `.mcp.json` (only those
/// approved there); those switched off for the folder are left out. Only what starts a program
/// (stdio) is a process.
pub fn claude_own_servers(claude_json: &Value, mcp_json: &Value, cwd: &str) -> Vec<Server> {
    let project = &claude_json["projects"][cwd];
    let strings = |v: &Value| -> HashSet<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(str::to_string))
            .collect()
    };
    let off = strings(&project["disabledMcpServers"]);
    let mut list = Vec::new();
    let mut add = |map: &Value, ok: &dyn Fn(&str) -> bool| {
        for (name, x) in map.as_object().into_iter().flatten() {
            let Some(command) = x["command"].as_str().filter(|c| !c.is_empty()) else {
                continue;
            };
            let stdio = x["type"].is_null() || x["type"] == "stdio";
            if stdio && !off.contains(name) && ok(name) {
                list.push(Server {
                    name: name.clone(),
                    command: command.to_string(),
                    args: x["args"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|a| a.as_str().map_or_else(|| a.to_string(), str::to_string))
                        .collect(),
                });
            }
        }
    };
    add(&claude_json["mcpServers"], &|_| true);
    add(&project["mcpServers"], &|_| true);
    let enabled = strings(&project["enabledMcpjsonServers"]);
    let disabled = strings(&project["disabledMcpjsonServers"]);
    let all = project["enableAllProjectMcpServers"] == true;
    add(&mcp_json["mcpServers"], &|name| {
        !disabled.contains(name) && (all || enabled.contains(name))
    });
    list
}

/// The MCP servers an ACP `mcpServers` list names (`{name, command, args}`).
pub fn acp_servers(list: &[Value]) -> Vec<Server> {
    list.iter()
        .filter_map(|s| {
            Some(Server {
                name: s["name"].as_str().unwrap_or("").to_string(),
                command: s["command"].as_str().filter(|c| !c.is_empty())?.to_string(),
                args: s["args"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|a| a.as_str().map(str::to_string))
                    .collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said() -> Value {
        json!({"kind": "user", "text": "hello"})
    }

    /// v2's `fake`: an idle chat where something was said; `with` more items.
    fn reason_of(state: &str, with: Vec<Value>, f: impl FnOnce(&mut ChatView)) -> &'static str {
        let mut items = vec![said()];
        items.extend(with);
        let mut v = ChatView {
            state,
            items: &items,
            ..ChatView::default()
        };
        f(&mut v);
        chat_reason(&v, 1_000_000).map_or("", |w| w.key)
    }

    #[test]
    fn the_chats_own_rules_keep_it_awake_one_by_one() {
        let r = |with: Vec<Value>| reason_of("idle", with, |_| {});
        assert_eq!(r(vec![]), "", "an idle chat with nothing going on");
        let empty = ChatView {
            state: "idle",
            ..ChatView::default()
        };
        assert_eq!(
            chat_reason(&empty, 0).unwrap().key,
            "empty",
            "nothing said yet"
        );
        assert_eq!(work_reason(&empty, 0), None, "no work of it to lose");
        let asks = [json!({"kind": "permission", "decision": null})];
        let empty_asking = ChatView {
            state: "idle",
            items: &asks,
            ..ChatView::default()
        };
        assert_eq!(
            work_reason(&empty_asking, 0).unwrap().key,
            "permission",
            "a question waits even in an empty chat"
        );
        for state in ["running", "permission", "starting"] {
            assert_eq!(reason_of(state, vec![], |_| {}), "state");
        }
        assert_eq!(
            r(vec![json!({"kind": "permission", "decision": null})]),
            "permission"
        );
        assert_eq!(
            r(vec![json!({"kind": "permission", "decision": "Allow"})]),
            ""
        );
        assert_eq!(
            r(vec![json!({"kind": "signin", "state": "ask"})]),
            "permission",
            "a sign-in card"
        );
        assert_eq!(reason_of("idle", vec![], |v| v.asking = true), "permission");
        assert_eq!(reason_of("idle", vec![], |v| v.queued = 1), "queued");
        for status in ["in_progress", "pending"] {
            assert_eq!(
                r(vec![json!({"kind": "tool", "status": status})]),
                "toolCall"
            );
        }
        assert_eq!(r(vec![json!({"kind": "tool", "status": "completed"})]), "");
        assert_eq!(
            r(vec![
                json!({"kind": "subagent", "state": "running", "tools": []})
            ]),
            "subagent"
        );
        assert_eq!(
            r(vec![json!({"kind": "subagent", "state": "done",
                "tools": [{"status": "in_progress"}]})]),
            "subagent",
            "a tool call inside one"
        );
        assert_eq!(
            r(vec![json!({"kind": "compaction", "status": "in_progress"})]),
            "compaction"
        );
        assert_eq!(reason_of("idle", vec![], |v| v.awaited = true), "awaited");
        assert_eq!(
            reason_of("idle", vec![], |v| v.self_turn_at =
                Some(1_000_000 - 60_000)),
            "selfTurn"
        );
        assert_eq!(
            reason_of("idle", vec![], |v| v.self_turn_at =
                Some(1_000_000 - SELF_TURN_QUIET_MS)),
            "",
            "quiet long enough"
        );
    }

    fn call(name: &str, input: Value, output: Value, at: i64) -> Scheduled {
        Scheduled {
            name: name.into(),
            input,
            output,
            at,
            failed: false,
        }
    }

    #[test]
    fn what_the_agent_scheduled_inside_itself_keeps_it_awake_until_it_is_over() {
        let now = 10_000_000;
        let w = |calls: &[Scheduled], started: Option<i64>| scheduled_work(calls, now, started);
        // A wakeup, until its time and a margin.
        let soon = call(
            "ScheduleWakeup",
            json!({"delaySeconds": 600}),
            Value::Null,
            now - 60_000,
        );
        assert_eq!(w(std::slice::from_ref(&soon), None), Some("wakeup"));
        let past = call(
            "ScheduleWakeup",
            json!({"delaySeconds": 60}),
            Value::Null,
            now - 60_000 - DUE_MARGIN_MS - 1000,
        );
        assert_eq!(w(&[past], None), None, "due and past its margin");
        let at = call(
            "ScheduleWakeup",
            json!({}),
            json!({"scheduledFor": now + 1000}),
            now - 5000,
        );
        assert_eq!(w(&[at], None), Some("wakeup"), "the time it said");
        // With no time known: until the agent began a turn on its own after it.
        let unknown = call("ScheduleWakeup", json!({}), Value::Null, now - 5000);
        assert_eq!(w(std::slice::from_ref(&unknown), None), Some("wakeup"));
        assert_eq!(w(std::slice::from_ref(&unknown), Some(now - 1000)), None);
        let stop = call(
            "ScheduleWakeup",
            json!({"stop": true}),
            Value::Null,
            now - 100,
        );
        assert_eq!(
            w(&[soon.clone(), stop], None),
            None,
            "stop ends the wakeups"
        );
        // A cron job, until deleted; a one-off one until it fired.
        let cron = call(
            "CronCreate",
            json!({"cron": "*/5 * * * *"}),
            json!({"id": "job-1"}),
            now - 5000,
        );
        assert_eq!(w(std::slice::from_ref(&cron), None), Some("cron"));
        let delete = call("CronDelete", json!({"id": "job-1"}), Value::Null, now - 100);
        assert_eq!(w(&[cron.clone(), delete], None), None);
        let other = call("CronDelete", json!({"id": "job-9"}), Value::Null, now - 100);
        assert_eq!(w(&[cron, other], None), Some("cron"), "another id");
        let once = call(
            "CronCreate",
            json!({"recurring": false}),
            json!(r#"{"id": "j2", "nextFireAt": 1}"#),
            now - 5000,
        );
        assert_eq!(w(&[once], None), None, "a one-off job past its time");
        // A watch, until its timeout; a persistent one for good; TaskStop ends it.
        let watch = call(
            "Monitor",
            json!({"timeout_ms": 60_000}),
            json!({"taskId": "t1"}),
            now - 30_000,
        );
        assert_eq!(w(std::slice::from_ref(&watch), None), Some("watch"));
        let stopped = call("TaskStop", json!({"task_id": "t1"}), Value::Null, now - 100);
        assert_eq!(w(&[watch, stopped], None), None);
        let forever = call(
            "Monitor",
            json!({"persistent": true}),
            Value::Null,
            now - 100 * 60 * 60 * 1000,
        );
        assert_eq!(w(&[forever], None), Some("watch"));
        let mut failed = soon;
        failed.failed = true;
        assert_eq!(w(&[failed], None), None, "a failed call set nothing");
    }

    fn p(pid: u32, ppid: u32, comm: &str, command: &str) -> Proc {
        Proc {
            pid,
            ppid,
            comm: comm.into(),
            command: command.into(),
            started: None,
            cpu_ms: None,
        }
    }

    fn server(command: &str, args: &[&str]) -> Server {
        Server {
            name: String::new(),
            command: command.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
        }
    }

    #[test]
    fn an_mcp_server_is_known_by_its_program_and_its_arguments() {
        let playwright = server("npx", &["-y", "@playwright/mcp@latest"]);
        assert!(is_server(
            &p(1, 0, "", "npm exec @playwright/mcp@latest"),
            &playwright
        ));
        assert!(is_server(
            &p(
                1,
                0,
                "",
                "node /usr/local/bin/npx -y @playwright/mcp@latest"
            ),
            &playwright
        ));
        let helper = "/Applications/X.app/Contents/MacOS/X Helper (Plugin)";
        assert!(
            is_server(
                &p(1, 0, helper, &format!("{helper} /x/mcp-server/server.js")),
                &server(helper, &["/x/mcp-server/server.js"])
            ),
            "a path with spaces"
        );
        let bare = server("github-mcp", &[]);
        assert!(is_server(&p(1, 0, "", "/usr/local/bin/github-mcp"), &bare));
        assert!(!is_server(&p(1, 0, "", "/usr/bin/vim"), &bare));
        assert!(!is_server(
            &p(1, 0, "", "node node_modules/.bin/vite"),
            &playwright
        ));
        assert!(
            !is_server(&p(1, 0, "/bin/zsh", "/bin/zsh -c github-mcp"), &bare),
            "a shell never is one"
        );
        assert_eq!(
            shown_name(&p(1, 0, "node", "node node_modules/.bin/vite --port 1")),
            "node vite"
        );
        assert_eq!(
            shown_name(&p(1, 0, "/usr/bin/pytest", "pytest -x")),
            "pytest"
        );
    }

    fn tree() -> Vec<Proc> {
        vec![
            p(10, 1, "node", "node /x/claude-agent-acp/dist/index.js"),
            p(
                11,
                10,
                "/usr/local/bin/claude",
                "/usr/local/bin/claude --output-format stream-json",
            ),
            p(
                12,
                11,
                "npm exec @playwright/mcp@latest",
                "npm exec @playwright/mcp@latest",
            ),
            p(13, 12, "node", "node /x/mcp-server-playwright"),
            p(
                14,
                11,
                "/opt/faustian-mcp",
                "/opt/faustian-mcp --chat hub:1",
            ),
            p(99, 1, "other", "other"),
        ]
    }

    fn known() -> Vec<Server> {
        vec![
            server("npx", &["-y", "@playwright/mcp@latest"]),
            server("/opt/faustian-mcp", &["--chat", "hub:1"]),
        ]
    }

    #[test]
    fn nothing_but_the_agent_and_its_mcp_servers_may_run_under_it() {
        let agent = Some("/usr/local/bin/claude");
        let quiet = tree_check(10, &tree(), agent, &known(), false);
        assert!(quiet.found && quiet.stranger.is_none(), "{quiet:?}");
        assert_eq!(quiet.pids.len(), 5);
        let mut vite = tree();
        vite.push(p(20, 11, "node", "node node_modules/.bin/vite --port 5173"));
        let t = tree_check(10, &vite, agent, &known(), false);
        let s = t.stranger.expect("a dev server");
        assert_eq!((s.pid, shown_name(&s)), (20, "node vite".to_string()));
        let mut shell = tree();
        shell.push(p(21, 11, "/bin/zsh", "/bin/zsh -c npm test"));
        shell.push(p(22, 21, "node", "node jest"));
        assert_eq!(
            tree_check(10, &shell, agent, &known(), false)
                .stranger
                .map(|s| s.pid),
            Some(21),
            "a shell the agent left running"
        );
        assert!(
            tree_check(10, &tree(), agent, &known()[1..], false)
                .stranger
                .is_some(),
            "an MCP-looking child it was not given: when in doubt, awake"
        );
        let mut under = tree();
        under.push(p(30, 13, "chrome", "chrome --headless"));
        let t = tree_check(10, &under, agent, &known(), false);
        assert_eq!(
            t.stranger.map(|s| s.pid),
            Some(30),
            "what a server started is work"
        );
        assert!(!tree_check(555, &tree(), agent, &known(), false).found);
        let mut consoles = tree();
        consoles.push(p(31, 10, "conhost.exe", "conhost.exe 0x4"));
        let t = tree_check(10, &consoles, agent, &known(), false);
        assert!(
            t.stranger.is_none() && t.pids.len() == 6,
            "a console host is part of it"
        );
        // Windows reuses ids: a process older than the agent is not its child.
        let mut root = p(10, 1, "node", "node adapter");
        root.started = Some(2000);
        let mut old = p(40, 10, "adb.exe", "adb.exe fork-server server");
        old.started = Some(1000);
        let mut new = p(41, 10, "node.exe", "node.exe vite");
        new.started = Some(3000);
        let t = tree_check(10, &[root.clone(), old.clone()], Some("claude"), &[], true);
        assert!(t.stranger.is_none() && t.pids == vec![10]);
        assert_eq!(
            tree_check(10, &[root, old, new], Some("claude"), &[], true)
                .stranger
                .map(|s| s.pid),
            Some(41)
        );
    }

    #[test]
    fn claude_codes_own_servers_come_from_the_accounts_settings_and_the_folders_approved_ones() {
        let claude = json!({
            "mcpServers": {"gh": {"command": "github-mcp"}, "web": {"type": "http", "url": "x"}},
            "projects": {"/w": {
                "mcpServers": {"pw": {"command": "npx", "args": ["@playwright/mcp"]}},
                "disabledMcpServers": ["gh"],
                "enabledMcpjsonServers": ["db"]}}});
        let mcp = json!({"mcpServers": {"db": {"command": "db-mcp", "args": ["--ro"]},
            "other": {"command": "x-mcp"}}});
        let names: Vec<String> = claude_own_servers(&claude, &mcp, "/w")
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, ["pw", "db"]);
        let elsewhere: Vec<String> = claude_own_servers(&claude, &mcp, "/v")
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(elsewhere, ["gh"], "another folder: its own switches");
    }

    #[test]
    fn an_agent_sleeps_only_after_a_window_of_at_most_its_share_of_a_core() {
        let key = |r: &(Option<Why>, Option<Sample>)| r.0.as_ref().map(|w| w.key);
        // The first look opens the window.
        let first = cpu_reason(None, 7, Some(1_000), 0, 50_000, 2);
        assert_eq!(key(&first), Some("measuring"));
        let open = first.1.unwrap();
        assert_eq!(
            open,
            Sample {
                pid: 7,
                cpu_ms: 1_000,
                at: 0
            }
        );
        // Not long enough yet: the same window goes on.
        let early = cpu_reason(Some(open), 7, Some(1_900), 40_000, 50_000, 2);
        assert_eq!((key(&early), early.1), (Some("measuring"), Some(open)));
        // 1 s of CPU over 50 s is 2%: not more than the limit, so it may sleep.
        assert_eq!(
            cpu_reason(Some(open), 7, Some(2_000), 50_000, 50_000, 2),
            (None, None)
        );
        // 3 s over 60 s is 5%: awake, saying how much, and a new window from now.
        let busy = cpu_reason(Some(open), 7, Some(4_000), 60_000, 50_000, 2);
        assert_eq!(busy.0, why_of("cpu", "5"));
        assert_eq!(
            busy.1,
            Some(Sample {
                pid: 7,
                cpu_ms: 4_000,
                at: 60_000
            })
        );
        // A new agent (another pid), or a CPU time that went back (another process): a new window.
        for (pid, cpu) in [(8, 5_000), (7, 10)] {
            let again = cpu_reason(Some(open), pid, Some(cpu), 60_000, 50_000, 2);
            assert_eq!(key(&again), Some("measuring"));
            assert_eq!(
                again.1,
                Some(Sample {
                    pid,
                    cpu_ms: cpu,
                    at: 60_000
                })
            );
        }
        // Unknown: awake, no window.
        assert_eq!(
            cpu_reason(Some(open), 7, None, 60_000, 50_000, 2),
            (why("noCheck"), None)
        );
        // A window of no length (a test's minute of 1 ms) is still a window once time passed.
        let zero = cpu_reason(None, 7, Some(0), 5, 0, 2).1;
        assert_eq!(
            key(&cpu_reason(zero, 7, Some(0), 5, 0, 2)),
            Some("measuring")
        );
        assert_eq!(cpu_reason(zero, 7, Some(0), 6, 0, 2), (None, None));
        assert_eq!(cpu_window_ms(60_000), 50_000, "v2's 50 s");
    }

    #[test]
    fn a_trees_cpu_time_is_all_of_its_processes_or_unknown() {
        let mut agent = p(10, 1, "/bin/claude-agent-acp", "claude-agent-acp");
        agent.cpu_ms = Some(300);
        let mut claude = p(11, 10, "/bin/claude", "claude");
        claude.cpu_ms = Some(700);
        let tree = tree_check(
            10,
            &[agent.clone(), claude.clone()],
            Some("claude"),
            &[],
            false,
        );
        assert_eq!((tree.stranger.is_none(), tree.cpu_ms), (true, Some(1_000)));
        claude.cpu_ms = None;
        let tree = tree_check(10, &[agent, claude], Some("claude"), &[], false);
        assert_eq!(tree.cpu_ms, None);
    }

    #[test]
    fn a_process_is_the_same_only_by_its_id_program_and_start_time() {
        let mut was = p(40, 1, "/bin/server", "server --stdio");
        was.started = Some(1_000);
        let mut now = was.clone();
        now.ppid = 1;
        now.cpu_ms = Some(5);
        assert!(same_process(&was, &now), "the same, whatever else changed");
        now.started = Some(1_002);
        assert!(same_process(&was, &now), "two seconds' rounding, as v2");
        now.started = Some(1_003);
        assert!(!same_process(&was, &now), "its id given to another since");
        now.started = Some(1_000);
        now.comm = "/bin/other".into();
        assert!(!same_process(&was, &now), "another program");
        let unknown = Proc {
            started: None,
            ..was.clone()
        };
        assert!(!same_process(&was, &unknown) && !same_process(&unknown, &unknown));
        let mut other = was.clone();
        other.pid = 41;
        assert!(!same_process(&was, &other));
    }
}
