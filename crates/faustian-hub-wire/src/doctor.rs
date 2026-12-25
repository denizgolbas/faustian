//! `faustian hub doctor` (HUB-39; plan/05-deep §7 "hub doctor (socket, lock, versions, schema hash,
//! ports, sidecars, v2 hub present?)", plan/11 §3.3).
//!
//! Checks, each `ok`, `info`, `warn` or `fail` (exit 1 when any fails, plan/11's `doctor` rule):
//!
//! | id | finds |
//! |---|---|
//! | `lock` | a **stale lock**: `hub.json` says a hub runs, its process (pid + start time) is gone and nothing holds `run/faustiand.lock`; or the lock held by someone who is not the hub `hub.json` names; or a live hub whose lock is not held |
//! | `socket` | a stale socket file, something answering without the lock, an address served by another user |
//! | `schema` | the running hub's `welcome.schema` against this build's (a **wrong schema hash** is a warning: features decide what works, plan/05-deep §3.3) |
//! | `sidecars` | a **missing sidecar** (`faustian-mcp`, `faustian-term`) beside this program or in `R/bin` |
//! | `v2-hub` | a **v2 hub running** at v2's address (`~/.faustian`), which Preview runs beside |
//!
//! The lock is probed with one non-blocking try, released at once, and only when the lock file is
//! already there (the doctor creates nothing). A starter that races the probe sees "busy" with no
//! settled hub in `hub.json` and tries again (`faustian_hub_life::start`), so the probe cannot make
//! a start give up. Everything else is read or dialled: `hub.json`, liveness, the address.

use faustian_hub_life::hub_json::{self, HubJson};
use faustian_hub_life::liveness::same_process;
use faustian_hub_life::{HubLock, LockAttempt, Root};
use faustian_link::discover::{self, Address};
use faustian_link::transport::Target;
use faustian_link::{ConnectOpts, Link, LinkError};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The CLI output schema version.
pub const CLI_SCHEMA: u32 = 1;

/// The sidecars faustiand starts (plan/05-deep §3.1: its own sockets to faustian-mcp and
/// faustian-term).
pub const SIDECARS: &[&str] = &["faustian-mcp", "faustian-term"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Info,
    Warn,
    Fail,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Status::Ok => "ok  ",
            Status::Info => "info",
            Status::Warn => "warn",
            Status::Fail => "FAIL",
        }
    }
}

/// One check's finding.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub status: Status,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
}

impl Check {
    fn new(id: &'static str, status: Status, text: impl Into<String>) -> Self {
        Check {
            id,
            status,
            text: text.into(),
            fix: None,
            detail: None,
        }
    }

    fn fix(mut self, f: impl Into<String>) -> Self {
        self.fix = Some(f.into());
        self
    }

    fn detail(mut self, d: Value) -> Self {
        self.detail = Some(d);
        self
    }
}

/// What `hub doctor --json` prints (plan/11 §5.2: `v`, `type`, `ok`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub v: u32,
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// No check failed.
    pub ok: bool,
    pub root: String,
    pub checks: Vec<Check>,
}

impl Report {
    pub fn check(&self, id: &str) -> Option<&Check> {
        self.checks.iter().find(|c| c.id == id)
    }

    /// The human form.
    pub fn text(&self) -> String {
        let mut s = format!("Faustian hub doctor ({})\n", self.root);
        for c in &self.checks {
            s.push_str(&format!("  {} {:<9} {}\n", c.status.word(), c.id, c.text));
            if let Some(f) = &c.fix {
                s.push_str(&format!("       {:<9} fix: {f}\n", ""));
            }
        }
        s.push_str(if self.ok {
            "No problems found.\n"
        } else {
            "Problems found.\n"
        });
        s
    }
}

/// What to look at.
#[derive(Debug, Clone)]
pub struct DoctorOpts {
    pub root: Root,
    /// The home whose v2 hub to look for (`~`); `None`: no v2 check.
    pub home: Option<PathBuf>,
    /// Where the sidecars should be, in order.
    pub sidecar_dirs: Vec<PathBuf>,
    /// Each dial and handshake.
    pub timeout: Duration,
    /// This build's op table hash.
    pub schema: String,
}

impl DoctorOpts {
    /// Defaults for a root: the home from the environment, the sidecars beside this program and
    /// in `R/bin`, 3 s per dial.
    pub fn new(root: Root) -> Self {
        let mut sidecar_dirs = Vec::new();
        if let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
        {
            sidecar_dirs.push(dir);
        }
        sidecar_dirs.push(root.path().join("bin"));
        DoctorOpts {
            root,
            home: discover::home_from_env(),
            sidecar_dirs,
            timeout: Duration::from_secs(3),
            schema: faustian_proto::SCHEMA_HASH.to_string(),
        }
    }
}

/// Runs every check.
pub async fn run(opts: &DoctorOpts) -> Report {
    let root = &opts.root;
    let mut checks = Vec::new();

    let json = hub_json::read(&root.hub_json());
    let answers = dial(&Target::from(root.address()), opts.timeout).await;
    match &json {
        Ok(j) => {
            let (lock, socket) = lock_and_socket(root, j.as_ref(), &answers);
            checks.push(lock);
            checks.push(socket);
        }
        Err(e) => checks.push(
            Check::new(
                "lock",
                Status::Fail,
                format!("cannot read {}: {e}", root.hub_json().display()),
            )
            .fix("remove what is at that path if it is not a plain file, then start again"),
        ),
    }
    checks.push(schema(opts, &answers).await);
    checks.push(sidecars(&opts.sidecar_dirs));
    checks.push(v2_hub(opts).await);

    Report {
        v: CLI_SCHEMA,
        kind: "hub.doctor",
        ok: checks.iter().all(|c| c.status != Status::Fail),
        root: root.path().display().to_string(),
        checks,
    }
}

/// What dialling the address gave.
#[derive(Debug)]
enum Dial {
    Answers,
    Nothing,
    /// Served by another user (faustian-link's owner check).
    WrongOwner(String),
    Other(String),
}

async fn dial(target: &Target, timeout: Duration) -> Dial {
    match tokio::time::timeout(timeout, target.dial()).await {
        Ok(Ok(_)) => Dial::Answers,
        Ok(Err(LinkError::NotRunning(_))) => Dial::Nothing,
        Ok(Err(LinkError::WrongOwner(why))) => Dial::WrongOwner(why),
        Ok(Err(e)) => Dial::Other(e.to_string()),
        Err(_) => Dial::Other(format!("no answer in {} ms", timeout.as_millis())),
    }
}

/// `starting`, `ready`, `draining`: the file says a hub runs (or is coming up). `stopping` and any
/// later word for an ended start (`failed`) do not.
fn claims_running(j: &HubJson) -> bool {
    matches!(j.state.as_str(), "starting" | "ready" | "draining")
}

fn probe_lock(root: &Root) -> Result<bool, String> {
    if !root.lock_file().exists() {
        return Ok(false);
    }
    match HubLock::try_acquire(root) {
        Ok(LockAttempt::Acquired(l)) => {
            l.release();
            Ok(false)
        }
        Ok(LockAttempt::Busy) => Ok(true),
        Err(e) => Err(e.to_string()),
    }
}

fn lock_and_socket(root: &Root, j: Option<&HubJson>, answers: &Dial) -> (Check, Check) {
    let lock_path = root.lock_file().display().to_string();
    let held = probe_lock(root);
    let alive = j.is_some_and(|j| same_process(j.pid, j.pid_start));
    let running = j.is_some_and(claims_running);
    let detail = json!({
        "lockFile": lock_path,
        "held": held.as_ref().ok(),
        "pid": j.map(|j| j.pid),
        "state": j.map(|j| j.state.as_str()),
        "alive": alive,
    });

    let lock = match (&held, running, alive) {
        (Err(e), _, _) => Check::new("lock", Status::Fail, format!("cannot probe {lock_path}: {e}")),
        (Ok(false), true, false) => {
            let j = j.expect("running");
            Check::new(
                "lock",
                Status::Fail,
                format!(
                    "stale lock: hub.json says {} for pid {}, which is gone, and nothing holds the lock. The last hub ended without stopping (killed or crashed).",
                    j.state.as_str(),
                    j.pid
                ),
            )
            .fix("start Faustian (or `faustian hub start`): the next start takes the lock, clears the leftovers and counts the crash")
        }
        (Ok(true), true, true) => Check::new(
            "lock",
            Status::Ok,
            format!(
                "held by the running hub (pid {}, {})",
                j.map(|j| j.pid).unwrap_or_default(),
                j.map(|j| j.state.as_str()).unwrap_or_default()
            ),
        ),
        (Ok(false), true, true) => Check::new(
            "lock",
            Status::Fail,
            format!(
                "hub.json names pid {} as a live hub, but nothing holds the lock (was {lock_path} removed or replaced?)",
                j.map(|j| j.pid).unwrap_or_default()
            ),
        )
        .fix("stop that hub (`faustian hub stop`) and start again"),
        (Ok(true), _, _) => Check::new(
            "lock",
            Status::Warn,
            "the lock is held, but not by a hub hub.json names: a hub that is starting or stopping right now, or a process it started that still holds a copy",
        )
        .fix("run the doctor again in a moment; if it stays, end the process that holds the lock"),
        (Ok(false), _, _) => Check::new("lock", Status::Ok, "no hub is running; the lock is free"),
    }
    .detail(detail);

    let address = match root.address() {
        Address::Socket(p) => p.display().to_string(),
        Address::Pipe(n) => n,
    };
    let socket_file = match root.address() {
        Address::Socket(p) => std::fs::symlink_metadata(p).is_ok(),
        Address::Pipe(_) => false,
    };
    let live_hub = alive && running && matches!(held, Ok(true));
    let socket = match answers {
        Dial::Answers if live_hub => Check::new("socket", Status::Ok, format!("the hub answers at {address}")),
        Dial::Answers => Check::new(
            "socket",
            Status::Fail,
            format!("something answers at {address}, but it is not the hub the lock and hub.json name"),
        )
        .fix("stop the program listening there; a hub started now would refuse to take the address"),
        Dial::WrongOwner(why) => Check::new("socket", Status::Fail, format!("{address}: {why}"))
            .fix("another user holds the hub's address; remove it or set FAUSTIAN_HOME to another folder"),
        Dial::Nothing if socket_file => Check::new(
            "socket",
            Status::Warn,
            format!("stale socket file at {address}: nothing answers there"),
        )
        .fix("the next start removes it"),
        Dial::Nothing if live_hub => Check::new(
            "socket",
            Status::Warn,
            format!("the hub (pid {}) is not listening at {address} yet", j.map(|j| j.pid).unwrap_or_default()),
        ),
        Dial::Nothing => Check::new("socket", Status::Ok, format!("nothing listens at {address}")),
        Dial::Other(why) => Check::new("socket", Status::Warn, format!("{address}: {why}")),
    }
    .detail(json!({ "address": address }));
    (lock, socket)
}

async fn schema(opts: &DoctorOpts, answers: &Dial) -> Check {
    if !matches!(answers, Dial::Answers) {
        return Check::new("schema", Status::Info, "not checked: no hub answers");
    }
    let mut c = ConnectOpts::local(opts.root.data_root(), "faustian-doctor");
    c.timeout = opts.timeout;
    let link = match Link::connect(c).await {
        Ok(l) => l,
        Err(e) => {
            return Check::new(
                "schema",
                Status::Warn,
                format!("could not talk to the hub: {e}"),
            );
        }
    };
    let w = link.hub();
    link.close().await;
    let ours = &opts.schema;
    let detail = json!({ "hub": w.schema, "ours": ours, "protocol": w.protocol });
    match &w.schema {
        Some(s) if s == ours => Check::new(
            "schema",
            Status::Ok,
            format!("the hub's op table matches this build ({})", short(s)),
        ),
        Some(s) => Check::new(
            "schema",
            Status::Warn,
            format!(
                "wrong schema hash: the hub's op table is {}, this build's is {}. They come from different builds; features decide what works, but update the older one.",
                short(s),
                short(ours)
            ),
        )
        .fix("update Faustian so the app, the CLI and the hub are one version (`faustian hub upgrade` restarts the hub)"),
        None => Check::new(
            "schema",
            Status::Warn,
            format!("the hub (protocol {}) sends no schema hash: an older hub", w.protocol),
        ),
    }
    .detail(detail)
}

fn short(hash: &str) -> &str {
    &hash[..hash.len().min(12)]
}

/// Where a sidecar binary is, if anywhere.
pub fn find_sidecar(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    dirs.iter().map(|d| d.join(&file)).find(|p| is_program(p))
}

fn is_program(p: &Path) -> bool {
    let Ok(m) = std::fs::metadata(p) else {
        return false;
    };
    #[cfg(unix)]
    let runnable = {
        use std::os::unix::fs::PermissionsExt;
        m.permissions().mode() & 0o111 != 0
    };
    #[cfg(not(unix))]
    let runnable = true;
    m.is_file() && runnable
}

fn sidecars(dirs: &[PathBuf]) -> Check {
    let found: Vec<(&str, Option<PathBuf>)> = SIDECARS
        .iter()
        .map(|n| (*n, find_sidecar(n, dirs)))
        .collect();
    let missing: Vec<&str> = found
        .iter()
        .filter(|(_, p)| p.is_none())
        .map(|(n, _)| *n)
        .collect();
    let detail = json!({
        "looked": dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>(),
        "found": found.iter().filter_map(|(n, p)| p.as_ref().map(|p| json!({"name": n, "path": p.display().to_string()}))).collect::<Vec<_>>(),
        "missing": missing,
    });
    if missing.is_empty() {
        return Check::new(
            "sidecars",
            Status::Ok,
            format!("{} found", SIDECARS.join(" and ")),
        )
        .detail(detail);
    }
    let looked: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
    Check::new(
        "sidecars",
        Status::Fail,
        format!(
            "missing sidecar{}: {} (looked in {})",
            if missing.len() > 1 { "s" } else { "" },
            missing.join(", "),
            looked.join(", ")
        ),
    )
    .fix("reinstall Faustian; the hub cannot run MCP tools or terminals without them")
    .detail(detail)
}

async fn v2_hub(opts: &DoctorOpts) -> Check {
    let Some(home) = &opts.home else {
        return Check::new("v2-hub", Status::Info, "not checked: no home folder known");
    };
    let address = discover::v2_address(home);
    if address == opts.root.address() {
        return Check::new(
            "v2-hub",
            Status::Info,
            "not checked: this data root is v2's own (~/.faustian)",
        );
    }
    let text = match &address {
        Address::Socket(p) => p.display().to_string(),
        Address::Pipe(n) => n.clone(),
    };
    let mut c = ConnectOpts::v2_home(home, "faustian-doctor");
    c.timeout = opts.timeout;
    match Link::connect(c).await {
        Ok(link) => {
            let w = link.hub();
            link.close().await;
            let pid = w.hub.as_ref().and_then(|h| h.pid);
            let what = if w.protocol < 4 { "a v2 hub" } else { "a Stable (v3) hub" };
            Check::new(
                "v2-hub",
                Status::Info,
                format!(
                    "{what} is running at {text} (protocol {}{}). Faustian Preview runs beside it with its own data; v2's windows keep their own sessions.",
                    w.protocol,
                    pid.map(|p| format!(", pid {p}")).unwrap_or_default()
                ),
            )
            .detail(json!({ "address": text, "protocol": w.protocol, "pid": pid, "running": true }))
        }
        Err(LinkError::NotRunning(_)) => Check::new("v2-hub", Status::Ok, "no v2 hub is running")
            .detail(json!({ "address": text, "running": false })),
        Err(e) => Check::new(
            "v2-hub",
            Status::Warn,
            format!("something answers at v2's address {text}, but not as a hub this build can talk to: {e}"),
        )
        .detail(json!({ "address": text, "running": true })),
    }
}
