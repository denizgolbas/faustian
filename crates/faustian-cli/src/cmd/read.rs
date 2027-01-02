//! The reading commands, in v2's words and documents (rfmv8x, HUB-35): `status`, `chat list`
//! (`chats`), `chat show` (`show`), `account list` (`accounts`), `project list` (`projects`) and
//! `perm list` (`permissions`). v2's test `extension/test/cli.test.js` runs against this binary
//! in the oracle's CLI lane; its texts, documents and exit codes are v2's.
//!
//! Every command but `status` first makes sure Faustian runs ([`ready`]): a hub with a window,
//! or one started `--headless` (v3's server with no screen). Otherwise it is not running (exit
//! 3), unless `--launch` (or `FAUSTIAN_LAUNCH=1`) starts the app and waits for its window.

use crate::ctx::Ctx;
use crate::docs::{
    AccountListDoc, AccountRow, ChatCounts, ChatListDoc, ChatRow, ChatShowDoc, PermCard,
    PermListDoc, ProjectListDoc, ProjectRow, StatusDoc, StatusWindow,
};
use crate::exit::{CliError, code};
use clap::ArgMatches;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// v2's message, word for word: scripts and v2's test look for it.
pub const NOT_RUNNING: &str = "Faustian is not running. Start it, or pass --launch.";
/// How long `hub.status` may take (v2's).
const STATUS_WAIT: Duration = Duration::from_secs(5);
/// How often a launch looks for the new window (v2's).
const LAUNCH_POLL: Duration = Duration::from_millis(400);
/// The preview app's bundle (`ci/mac_preview_app.sh`), which `open -b` starts on macOS.
const MAC_BUNDLE: &str = "dev.faustian.preview";

fn not_running() -> CliError {
    CliError::new("not-running", code::NOT_RUNNING, NOT_RUNNING)
}

/// A flag of the command, false when it has none by that name.
pub(crate) fn flag(m: &ArgMatches, id: &str) -> bool {
    matches!(m.try_get_one::<bool>(id), Ok(Some(true)))
}

/// A value of the command, `None` when not given or when it has no such argument.
pub(crate) fn value(m: &ArgMatches, id: &str) -> Option<String> {
    m.try_get_one::<String>(id).ok().flatten().cloned()
}

/// `--name N`: a whole number (v2's message otherwise, exit 2).
fn whole(m: &ArgMatches, id: &str) -> Result<Option<u64>, CliError> {
    match value(m, id) {
        None => Ok(None),
        Some(v) => v.parse::<u64>().map(Some).map_err(|_| {
            let shown = if v.is_empty() { "nothing" } else { v.as_str() };
            CliError::usage(format!("--{id} must be a whole number, not {shown}"))
        }),
    }
}

/// A flag of v3's form of a command that this build does not run yet.
fn not_yet(m: &ArgMatches, ids: &[&str]) -> Result<(), CliError> {
    for id in ids {
        if flag(m, id) || value(m, id).is_some() {
            return Err(CliError::not_available(format!(
                "--{id} is not in this build yet"
            )));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- is Faustian running?

/// The hub's `hub.status`, or `None` when no hub answers.
fn hub_status(ctx: &mut Ctx) -> Result<Option<Map<String, Value>>, CliError> {
    // A socket nothing listens on (a stale file, say: an I/O error, exit 1) is no hub, as v2
    // took it. A hub that answers and refuses (versions, owner, token) is not this.
    match ctx.link() {
        Err(e) if e.exit == code::NOT_RUNNING || e.exit == code::FAILED => return Ok(None),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    match ctx.call_within("hub.status", json!({}), Some(STATUS_WAIT)) {
        Ok(Value::Object(o)) => Ok(Some(o)),
        Ok(_) => Ok(Some(Map::new())),
        Err(e) if e.exit == code::NOT_RUNNING => Ok(None),
        Err(e) => Err(e),
    }
}

/// Whether the hub serves: it has a window (v2's rule), or it runs with no screen.
fn serves(status: &Map<String, Value>) -> bool {
    status
        .get("windows")
        .and_then(Value::as_array)
        .is_some_and(|w| !w.is_empty())
        || status.get("headless") == Some(&Value::Bool(true))
}

/// Faustian, running: the hub's `hub.status`. Not running: `--launch` starts it (with `folder`
/// open), otherwise exit 3.
pub(crate) fn ready(ctx: &mut Ctx, folder: Option<&Path>) -> Result<Map<String, Value>, CliError> {
    if let Some(status) = hub_status(ctx)?
        && serves(&status)
    {
        return Ok(status);
    }
    if !ctx.global.launch {
        return Err(not_running());
    }
    launch_and_wait(ctx, folder)
}

/// How this computer starts Faustian: `FAUSTIAN_LAUNCH_COMMAND` (a shell line; the folder comes
/// after it), else the app on macOS, else `FAUSTIAN_EDITOR`.
fn launch_command(folder: Option<&Path>) -> Option<Command> {
    let folder: Vec<&Path> = folder.into_iter().collect();
    if let Some(line) = crate::process_env("FAUSTIAN_LAUNCH_COMMAND") {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let shell = crate::process_env("COMSPEC").unwrap_or_else(|| "cmd.exe".into());
            let mut words = vec![line];
            words.extend(folder.iter().map(|f| format!("\"{}\"", f.display())));
            let mut c = Command::new(shell);
            c.raw_arg(format!("/d /s /c \"{}\"", words.join(" ")));
            return Some(c);
        }
        #[cfg(not(windows))]
        {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", &format!("{line} \"$@\""), "sh"])
                .args(&folder);
            return Some(c);
        }
    }
    if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.args(["-b", MAC_BUNDLE]).args(&folder);
        return Some(c);
    }
    crate::process_env("FAUSTIAN_EDITOR").map(|editor| {
        let mut c = Command::new(editor);
        c.args(&folder);
        c
    })
}

/// Starts Faustian and waits until its hub has a window (or `--launch-timeout` passes).
fn launch_and_wait(ctx: &mut Ctx, folder: Option<&Path>) -> Result<Map<String, Value>, CliError> {
    let Some(mut cmd) = launch_command(folder) else {
        return Err(CliError::new(
            "not-running",
            code::NOT_RUNNING,
            "Faustian is not running, and this command cannot start it here. Start it, then try again.",
        ));
    };
    ctx.out.note("Starting Faustian…");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_remove("ELECTRON_RUN_AS_NODE");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own process group: the app outlives this command and its terminal's Ctrl+C.
        cmd.process_group(0);
    }
    cmd.spawn()
        .map_err(|e| CliError::failed(format!("cannot start Faustian: {e}")))?;
    let deadline = Instant::now() + ctx.global.launch_timeout;
    loop {
        // The app's window comes when it comes; nothing tells this process, so it looks.
        std::thread::sleep(LAUNCH_POLL);
        if let Some(status) = hub_status(ctx)?
            && serves(&status)
        {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(CliError::new(
                "not-running",
                code::NOT_RUNNING,
                "Faustian did not start in time.",
            ));
        }
    }
}

// ---------------------------------------------------------------- the hub's lists

fn rows_of(data: Value, key: &str) -> Vec<Value> {
    match data {
        Value::Array(a) => a,
        Value::Object(mut o) => match o.shift_remove(key) {
            Some(Value::Array(a)) => a,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The chats the hub has (`chats.list`).
fn chats(ctx: &mut Ctx, args: Value) -> Result<Vec<Value>, CliError> {
    Ok(rows_of(ctx.call("chats.list", args)?, "chats"))
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn count(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// A hub's chat row in v2's fields (a v3 hub may leave some out).
fn chat_row(v: Value) -> ChatRow {
    let Value::Object(mut o) = v else {
        return chat_row(json!({}));
    };
    let mut take = |k: &str| match o.shift_remove(k) {
        Some(Value::String(s)) => Some(s),
        Some(other) if !other.is_null() => Some(other.to_string()),
        _ => None,
    };
    let key = take("key").unwrap_or_default();
    let window = take("window").unwrap_or_default();
    let nickname = take("nickname").unwrap_or_default();
    let tool = take("tool").unwrap_or_default();
    let tool_name = take("toolName").unwrap_or_else(|| tool.clone());
    let account = take("account")
        .or_else(|| take("accountLabel"))
        .unwrap_or_default();
    let folder = take("folder").or_else(|| take("cwd")).unwrap_or_default();
    let state = take("state").unwrap_or_default();
    let waiting_permission = o
        .remove("waitingPermission")
        .and_then(|v| v.as_bool())
        .unwrap_or(state == "permission");
    let auto_approve = o
        .remove("autoApprove")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    ChatRow {
        key,
        window,
        nickname,
        tool,
        tool_name,
        account,
        folder,
        state,
        waiting_permission,
        auto_approve,
        more: o,
    }
}

/// The chat `handle` names, v2's way: its key, its nickname, the nickname's last word, a start
/// of its key (or of the key's chat part), each in turn; the first that finds any decides.
fn resolve(list: &[Value], handle: &str) -> Result<Value, CliError> {
    let handle = handle.trim();
    if handle.is_empty() {
        return Err(CliError::usage("which chat? Give its nickname or key"));
    }
    let lower = handle.to_lowercase();
    let nick = |x: &Value| text(x, "nickname").to_lowercase();
    let tries: [&dyn Fn(&Value) -> bool; 4] = [
        &|x| text(x, "key") == handle,
        &|x| nick(x) == lower,
        &|x| nick(x).split_whitespace().last() == Some(lower.as_str()),
        &|x| {
            let key = text(x, "key");
            key.starts_with(handle)
                || key
                    .split_once(':')
                    .is_some_and(|(_, chat)| chat.starts_with(handle))
        },
    ];
    for t in tries {
        let hits: Vec<&Value> = list.iter().filter(|x| t(x)).collect();
        match hits.len() {
            0 => continue,
            1 => return Ok(hits[0].clone()),
            n => {
                let names: Vec<String> = hits
                    .iter()
                    .map(|x| format!("{} ({})", text(x, "nickname"), text(x, "key")))
                    .collect();
                return Err(CliError::new(
                    "ambiguous",
                    code::NOT_FOUND,
                    format!("{handle} names {n} chats: {}", names.join(", ")),
                ));
            }
        }
    }
    Err(CliError::new(
        "no-chat",
        code::NOT_FOUND,
        format!("no chat named {handle}"),
    ))
}

// ---------------------------------------------------------------- text

/// Colour, or none: v2's painter.
#[derive(Clone, Copy)]
pub(crate) struct Paint(pub bool);

impl Paint {
    fn wrap(self, on: &str, off: &str, s: &str) -> String {
        if self.0 {
            format!("\x1b[{on}m{s}\x1b[{off}m")
        } else {
            s.to_string()
        }
    }
    pub fn bold(self, s: &str) -> String {
        self.wrap("1", "22", s)
    }
    pub fn dim(self, s: &str) -> String {
        self.wrap("2", "22", s)
    }
    pub fn green(self, s: &str) -> String {
        self.wrap("32", "39", s)
    }
    pub fn red(self, s: &str) -> String {
        self.wrap("31", "39", s)
    }
    pub fn yellow(self, s: &str) -> String {
        self.wrap("33", "39", s)
    }
    pub fn cyan(self, s: &str) -> String {
        self.wrap("36", "39", s)
    }
}

/// How wide `s` shows, v2's way: without colour codes, in UTF-16 units.
fn width(s: &str) -> usize {
    let mut n = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            for d in chars.by_ref() {
                if d == 'm' {
                    break;
                }
            }
            continue;
        }
        n += c.len_utf16();
    }
    n
}

/// v2's table: every column but the last as wide as its widest cell and two spaces; no spaces
/// at a line's end.
pub(crate) fn table(rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..cols)
        .map(|i| {
            rows.iter()
                .map(|r| r.get(i).map_or(0, |c| width(c)))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = String::new();
    for r in rows {
        let mut line = String::new();
        for (i, cell) in r.iter().enumerate() {
            line.push_str(cell);
            if i + 1 < r.len() {
                line.push_str(&" ".repeat(widths[i] - width(cell) + 2));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A chat state in words (v2's `render.state`).
fn state_word(state: &str) -> &str {
    match state {
        "running" => "working",
        "permission" => "waiting for permission",
        other => other,
    }
}

/// `~/…` for a path in the home folder.
fn tilde(path: &str) -> String {
    if let Some(home) = crate::process_env("HOME").or_else(|| crate::process_env("USERPROFILE"))
        && let Ok(rest) = Path::new(path).strip_prefix(&home)
    {
        return if rest.as_os_str().is_empty() {
            "~".into()
        } else {
            format!("~/{}", rest.display())
        };
    }
    path.to_string()
}

/// A tool call's status in words, coloured.
fn tool_status(p: Paint, status: &str) -> String {
    match status {
        "completed" => p.green("done"),
        "failed" => p.red("failed"),
        "in_progress" | "pending" => p.yellow("running"),
        other => p.dim(other),
    }
}

/// One of a chat's items as text (v2's `render.item`); it may be more than one line.
fn render_item(item: &Value, nickname: &str, p: Paint) -> String {
    let kind = text(item, "kind");
    match kind {
        "user" => {
            let from = text(item, "from");
            let from = if from.is_empty() {
                String::new()
            } else {
                p.dim(&format!("[{from}] "))
            };
            format!("{} {from}{}", p.cyan("›"), text(item, "text"))
        }
        "agent" => format!("{} {}", p.bold(&format!("{nickname}:")), text(item, "text")),
        "thought" => p.dim(&format!("(thinking) {}", text(item, "text"))),
        "tool" => {
            let mut out = format!(
                "{} {} {} {}",
                p.dim("•"),
                text(item, "title"),
                p.dim("·"),
                tool_status(p, text(item, "status"))
            );
            let changes = item.get("changes").and_then(Value::as_array);
            match changes {
                Some(cs) if !cs.is_empty() => {
                    for c in cs {
                        out.push('\n');
                        out.push_str(&p.dim(&format!(
                            "  +{} −{} {}",
                            count(c, "added"),
                            count(c, "removed"),
                            text(c, "path")
                        )));
                    }
                }
                _ => {
                    for path in item
                        .get("paths")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        out.push_str(&format!("\n  {}", path.as_str().unwrap_or("")));
                    }
                }
            }
            out
        }
        "permission" => render_card(item, p),
        "plan" => {
            let mut out = p.dim("Plan:");
            for e in item
                .get("entries")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                out.push_str(&format!("\n  {}", e.as_str().unwrap_or("")));
            }
            out
        }
        "subagent" => format!(
            "{} {} {} {}",
            p.dim("↳"),
            text(item, "title"),
            p.dim("·"),
            tool_status(p, text(item, "state"))
        ),
        "compaction" => p.dim(&format!(
            "(conversation compacted: {})",
            text(item, "status")
        )),
        _ => {
            let t = text(item, "text");
            p.dim(&format!("({})", if t.is_empty() { kind } else { t }))
        }
    }
}

/// A permission card: its title, whether it was answered, its detail, and (open) its options.
fn render_card(card: &Value, p: Paint) -> String {
    let title = text(card, "title");
    let title = if title.is_empty() {
        "Permission"
    } else {
        title
    };
    let decision = card.get("decision").filter(|d| !d.is_null());
    let mut out = format!("{} {}", p.yellow("?"), p.bold(title));
    match decision {
        Some(Value::String(d)) => out.push_str(&p.dim(&format!(" · {d}"))),
        Some(Value::Bool(false)) | None => out.push_str(&p.yellow(" · waiting")),
        Some(_) => out.push_str(" · answered"),
    }
    let detail = text(card, "detail");
    if !detail.is_empty() {
        for line in detail.lines() {
            out.push_str(&format!("\n  {line}"));
        }
    }
    if decision.is_none() {
        for o in card
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let kind = text(o, "kind");
            let kind = if kind.is_empty() {
                String::new()
            } else {
                p.dim(&format!(" ({kind})"))
            };
            out.push_str(&format!(
                "\n  {} {}{kind}",
                p.dim(&format!("[{}]", text(o, "id"))),
                text(o, "label")
            ));
        }
        out.push('\n');
        out.push_str(&p.dim(&format!("  card {}", text(card, "id"))));
    }
    out
}

// ---------------------------------------------------------------- status

/// `faustian status`: whether Faustian runs, its windows and chats (exit 3 when not). It never
/// starts anything, `--launch` or not.
pub fn status(ctx: &mut Ctx, _: &ArgMatches) -> Result<i32, CliError> {
    let Some(mut hub) = hub_status(ctx)?.filter(serves) else {
        let doc = StatusDoc {
            running: false,
            protocol: None,
            phone: None,
            windows: None,
            chats: None,
            hub: Map::new(),
        };
        ctx.out
            .doc(&doc, |w| writeln!(w, "Faustian is not running."))?;
        return Ok(code::NOT_RUNNING);
    };
    let list = chats(ctx, json!({}))?;
    let n = |state: &str| list.iter().filter(|c| text(c, "state") == state).count() as u64;
    let counts = ChatCounts {
        total: list.len() as u64,
        working: n("running"),
        waiting: n("permission"),
        idle: n("idle"),
    };
    let protocol = hub
        .shift_remove("protocol")
        .and_then(|p| p.as_u64())
        .unwrap_or(0);
    let phone = hub
        .remove("phone")
        .and_then(|p| p.as_bool())
        .unwrap_or(false);
    let windows: Vec<StatusWindow> = rows_of(hub.shift_remove("windows").unwrap_or_default(), "")
        .into_iter()
        .map(|w| {
            let Value::Object(mut o) = w else {
                return StatusWindow {
                    id: String::new(),
                    label: String::new(),
                    chats: 0,
                    more: Map::new(),
                };
            };
            let mut s = |k: &str| match o.shift_remove(k) {
                Some(Value::String(s)) => s,
                _ => String::new(),
            };
            let (id, label) = (s("id"), s("label"));
            let chats = o
                .shift_remove("chats")
                .and_then(|c| c.as_u64())
                .unwrap_or(0);
            StatusWindow {
                id,
                label,
                chats,
                more: o,
            }
        })
        .collect();
    // v3's hub counts its chats in `chats`; this document's `chats` is v2's counts.
    hub.shift_remove("chats");
    hub.shift_remove("running");
    let headless = hub.get("headless") == Some(&Value::Bool(true));
    let doc = StatusDoc {
        running: true,
        protocol: Some(protocol),
        phone: Some(phone),
        windows: Some(windows),
        chats: Some(counts),
        hub,
    };
    let p = Paint(ctx.out.color);
    ctx.out.doc(&doc, |w| {
        let ws = doc.windows.as_deref().unwrap_or_default();
        let c = doc.chats.as_ref().expect("set above");
        writeln!(
            w,
            "Faustian is running: {}, {} ({} working, {} waiting for permission).",
            plural(ws.len() as u64, "window", "windows"),
            plural(c.total, "chat", "chats"),
            c.working,
            c.waiting
        )?;
        writeln!(
            w,
            "Phone access is {}.",
            if doc.phone == Some(true) {
                p.green("on")
            } else {
                "off".into()
            }
        )?;
        if ws.is_empty() && headless {
            writeln!(w, "The hub runs headless: no window.")?;
        }
        let rows: Vec<Vec<String>> = ws
            .iter()
            .map(|x| {
                let name = if x.label.is_empty() { &x.id } else { &x.label };
                vec![
                    format!("  {name}"),
                    p.dim(&plural(x.chats, "chat", "chats")),
                ]
            })
            .collect();
        w.write_all(table(&rows).as_bytes())
    })?;
    Ok(code::OK)
}

// ---------------------------------------------------------------- chats

/// Whether `child` is `dir` or in it (as given, or with both resolved).
fn inside(child: &str, dir: &Path) -> bool {
    if child.is_empty() {
        return false;
    }
    let child = Path::new(child);
    if child.starts_with(dir) {
        return true;
    }
    match (child.canonicalize(), dir.canonicalize()) {
        (Ok(c), Ok(d)) => c.starts_with(d),
        _ => false,
    }
}

/// `~` and a relative path, made whole. A path from the root stays as it is: on Windows `/p` has
/// no drive, and the hub's folders are compared as it gives them.
fn full_path(p: &str) -> PathBuf {
    let home = crate::process_env("HOME").or_else(|| crate::process_env("USERPROFILE"));
    let p = match (p.strip_prefix("~"), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            PathBuf::from(format!("{home}{rest}"))
        }
        _ => PathBuf::from(p),
    };
    if p.has_root() {
        return p;
    }
    std::path::absolute(&p).unwrap_or(p)
}

/// `faustian chat list` (v2's `chats`): every chat, filtered here as v2 does.
pub fn chat_list(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    ready(ctx, None)?;
    let args = if flag(m, "all-machines") {
        json!({"machine": "*"})
    } else {
        json!({})
    };
    let mut list = chats(ctx, args)?;
    if flag(m, "waiting") {
        list.retain(|x| text(x, "state") == "permission");
    }
    if let Some(s) = value(m, "state") {
        list.retain(|x| text(x, "state") == s);
    }
    if let Some(t) = value(m, "tool") {
        let t = t.to_lowercase();
        list.retain(|x| {
            text(x, "tool").to_lowercase() == t || text(x, "toolName").to_lowercase().contains(&t)
        });
    }
    if let Some(f) = value(m, "folder") {
        let f = full_path(&f);
        list.retain(|x| {
            let folder = if x.get("folder").is_some() {
                text(x, "folder")
            } else {
                text(x, "cwd")
            };
            inside(folder, &f)
        });
    }
    if let Some(win) = value(m, "window") {
        let lower = win.to_lowercase();
        list.retain(|x| text(x, "window") == win || text(x, "windowLabel").to_lowercase() == lower);
    }
    let doc = ChatListDoc {
        chats: list.into_iter().map(chat_row).collect(),
    };
    if doc.chats.is_empty() && !ctx.out.json {
        ctx.out.note("No open chats.");
        return Ok(code::OK);
    }
    let p = Paint(ctx.out.color);
    ctx.out.doc(&doc, |w| {
        let machines = doc.chats.iter().any(|c| c.more.contains_key("machine"));
        let mut head = vec!["CHAT", "AGENT", "STATE", "PROJECT", "TITLE"];
        if machines {
            head.insert(0, "COMPUTER");
        }
        let mut rows = vec![head.iter().map(|h| p.dim(h)).collect::<Vec<_>>()];
        for c in &doc.chats {
            let more = |k: &str| c.more.get(k).and_then(Value::as_str).unwrap_or("");
            let mut state = state_word(&c.state).to_string();
            if c.auto_approve {
                state.push_str(&p.yellow(" auto"));
            }
            let project = if more("project").is_empty() {
                tilde(&c.folder)
            } else {
                more("project").to_string()
            };
            let mut row = vec![
                p.bold(&c.nickname),
                if c.account.is_empty() {
                    c.tool_name.clone()
                } else {
                    format!("{}/{}", c.tool_name, c.account)
                },
                state,
                project,
                more("title").to_string(),
            ];
            if machines {
                let machine = more("machine");
                row.insert(
                    0,
                    if machine.is_empty() { "this" } else { machine }.to_string(),
                );
            }
            rows.push(row);
        }
        w.write_all(table(&rows).as_bytes())
    })?;
    Ok(code::OK)
}

// ---------------------------------------------------------------- show

/// `faustian chat show <chat>` (v2's `show`): the chat's last items (`--last`, 20, at most 100).
pub fn chat_show(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    not_yet(m, &["all", "full"])?;
    let last = whole(m, "last")?.filter(|n| *n > 0).unwrap_or(20).min(100);
    let before = whole(m, "before")?;
    let max_chars = whole(m, "max-chars")?.unwrap_or(4000);
    ready(ctx, None)?;
    let list = chats(ctx, json!({}))?;
    let chat = resolve(&list, &value(m, "chat").unwrap_or_default())?;
    let key = text(&chat, "key").to_string();
    let nickname = text(&chat, "nickname").to_string();
    let mut args = json!({"chat": key, "limit": last, "maxChars": max_chars});
    if let Some(b) = before {
        args["before"] = json!(b);
    }
    let page = ctx.call("chat.read", args)?;
    let state = match text(&page, "state") {
        "" => text(&chat, "state").to_string(),
        s => s.to_string(),
    };
    let doc = ChatShowDoc {
        chat: key,
        nickname,
        state,
        total: count(&page, "total"),
        next_before: page
            .get("nextBefore")
            .and_then(Value::as_u64)
            .filter(|n| *n > 0),
        items: page
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        permission: page.get("permission").filter(|p| !p.is_null()).cloned(),
    };
    let p = Paint(ctx.out.color);
    ctx.out.doc(&doc, |w| {
        if let Some(n) = doc.next_before {
            writeln!(
                w,
                "{}",
                p.dim(&format!("({n} earlier items; --last N shows more)"))
            )?;
        }
        for item in &doc.items {
            writeln!(w, "{}", render_item(item, &doc.nickname, p))?;
        }
        writeln!(w, "{}", p.dim(&format!("[{}]", state_word(&doc.state))))
    })?;
    Ok(code::OK)
}

// ---------------------------------------------------------------- accounts, projects

/// `faustian account list` (v2's `accounts`).
pub fn account_list(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    not_yet(m, &["usage"])?;
    ready(ctx, None)?;
    let rows = rows_of(ctx.call("accounts.list", json!({}))?, "accounts");
    let doc = AccountListDoc {
        accounts: rows
            .into_iter()
            .map(|v| {
                let Value::Object(mut o) = v else {
                    return AccountRow {
                        id: String::new(),
                        tool_name: String::new(),
                        label: String::new(),
                        more: Map::new(),
                    };
                };
                let id = text(&Value::Object(o.clone()), "id").to_string();
                o.shift_remove("id");
                let tool_name = match o.shift_remove("toolName") {
                    Some(Value::String(s)) => s,
                    _ => text(&Value::Object(o.clone()), "tool").to_string(),
                };
                let label = match o.shift_remove("label") {
                    Some(Value::String(s)) if !s.is_empty() => s,
                    _ => id.clone(),
                };
                AccountRow {
                    id,
                    tool_name,
                    label,
                    more: o,
                }
            })
            .collect(),
    };
    if doc.accounts.is_empty() && !ctx.out.json {
        ctx.out
            .note("No accounts yet. Add one in Faustian's Accounts panel.");
        return Ok(code::OK);
    }
    let p = Paint(ctx.out.color);
    ctx.out.doc(&doc, |w| {
        let head = [
            "ID",
            "AGENT",
            "LABEL",
            "GROUP",
            "SIGNED IN",
            "PLAN",
            "USAGE",
        ];
        let mut rows = vec![head.iter().map(|h| p.dim(h)).collect::<Vec<_>>()];
        for a in &doc.accounts {
            let more = |k: &str| a.more.get(k).and_then(Value::as_str).unwrap_or("");
            let signed_in = if a.more.get("signedIn") == Some(&Value::Bool(false)) {
                p.red("no")
            } else {
                "yes".into()
            };
            let usage: Vec<String> = a
                .more
                .get("usage")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|u| {
                    let pct = u.get("percent").and_then(Value::as_f64).unwrap_or(0.0);
                    let s = format!("{} {}%", text(u, "name"), pct.round());
                    if pct >= 90.0 {
                        p.red(&s)
                    } else if pct >= 70.0 {
                        p.yellow(&s)
                    } else {
                        s
                    }
                })
                .collect();
            rows.push(vec![
                a.id.clone(),
                a.tool_name.clone(),
                p.bold(&a.label),
                more("group").to_string(),
                signed_in,
                more("plan").to_string(),
                usage.join(" · "),
            ]);
        }
        w.write_all(table(&rows).as_bytes())
    })?;
    Ok(code::OK)
}

fn unknown_op(e: &CliError) -> bool {
    e.code == "unknown-op" || e.message.starts_with("unknown operation")
}

/// `faustian project list` (v2's `projects`): the folders Faustian knows (`projects.list`); a
/// hub without that op (v3's) gives its projects (`project.list`) instead.
pub fn project_list(ctx: &mut Ctx, _: &ArgMatches) -> Result<i32, CliError> {
    ready(ctx, None)?;
    let rows: Vec<ProjectRow> = match ctx.call("projects.list", json!({})) {
        Ok(data) => rows_of(data, "projects")
            .into_iter()
            .map(|v| {
                let mut o = match v {
                    Value::Object(o) => o,
                    _ => Map::new(),
                };
                let mut s = |k: &str| match o.shift_remove(k) {
                    Some(Value::String(s)) => s,
                    _ => String::new(),
                };
                let (name, path) = (s("name"), s("path"));
                ProjectRow {
                    name,
                    path,
                    more: o,
                }
            })
            .collect(),
        Err(e) if unknown_op(&e) => rows_of(ctx.call("project.list", json!({}))?, "projects")
            .into_iter()
            .map(|v| {
                let o = match v {
                    Value::Object(o) => o,
                    _ => Map::new(),
                };
                let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                let path = s("folder");
                let name = match s("title") {
                    t if t.is_empty() => Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    t => t,
                };
                ProjectRow {
                    name,
                    path,
                    more: o,
                }
            })
            .collect(),
        Err(e) => return Err(e),
    };
    let doc = ProjectListDoc { projects: rows };
    if doc.projects.is_empty() && !ctx.out.json {
        ctx.out
            .note("No known projects yet: open a folder in Faustian, or start an agent in one.");
        return Ok(code::OK);
    }
    let p = Paint(ctx.out.color);
    ctx.out.doc(&doc, |w| {
        let rows: Vec<Vec<String>> = doc
            .projects
            .iter()
            .map(|x| {
                let display = x
                    .more
                    .get("display")
                    .and_then(Value::as_str)
                    .map_or_else(|| tilde(&x.path), str::to_string);
                let open = if x.more.get("open") == Some(&Value::Bool(true)) {
                    p.green("open")
                } else {
                    String::new()
                };
                vec![p.bold(&x.name), display, open]
            })
            .collect();
        w.write_all(table(&rows).as_bytes())
    })?;
    Ok(code::OK)
}

// ---------------------------------------------------------------- permissions

/// `faustian perm list [chat]` (v2's `permissions`): the open cards, each chat's newest, the
/// chat that waits longest first.
pub fn perm_list(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    ready(ctx, None)?;
    let args = if flag(m, "all-machines") {
        json!({"machine": "*"})
    } else {
        json!({})
    };
    let list = chats(ctx, args)?;
    let waiting: Vec<Value> = match value(m, "chat") {
        Some(handle) => vec![resolve(&list, &handle)?],
        None => {
            let mut w: Vec<Value> = list
                .into_iter()
                .filter(|x| text(x, "state") == "permission")
                .collect();
            w.sort_by_key(|x| count(x, "lastActivity"));
            w
        }
    };
    let mut cards = Vec::new();
    for chat in waiting {
        let key = text(&chat, "key").to_string();
        let page = ctx.call("chat.read", json!({"chat": key, "limit": 1}))?;
        let Some(Value::Object(mut card)) = page.get("permission").cloned() else {
            continue;
        };
        let mut s = |k: &str| match card.shift_remove(k) {
            Some(Value::String(s)) => s,
            _ => String::new(),
        };
        let (id, title) = (s("id"), s("title"));
        let options = match card.shift_remove("options") {
            Some(Value::Array(a)) => a,
            _ => Vec::new(),
        };
        card.shift_remove("chat");
        card.shift_remove("nickname");
        cards.push(PermCard {
            chat: key,
            nickname: text(&chat, "nickname").to_string(),
            id,
            title,
            options,
            more: card,
        });
    }
    let doc = PermListDoc { permissions: cards };
    if doc.permissions.is_empty() && !ctx.out.json {
        ctx.out.note("No permission card is waiting.");
        return Ok(code::OK);
    }
    let p = Paint(ctx.out.color);
    ctx.out.doc(&doc, |w| {
        for c in &doc.permissions {
            let mut card = Map::new();
            card.insert("id".into(), json!(c.id));
            card.insert("title".into(), json!(c.title));
            card.insert("options".into(), json!(c.options));
            card.extend(c.more.clone());
            writeln!(
                w,
                "{} {}",
                p.bold(&format!("{}:", c.nickname)),
                render_card(&Value::Object(card), p)
            )?;
        }
        Ok(())
    })?;
    Ok(code::OK)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(key: &str, nickname: &str) -> Value {
        json!({"key": key, "nickname": nickname})
    }

    #[test]
    fn a_chat_by_key_nickname_last_word_and_key_start() {
        let list = [
            chat("0a1b2c3d:c1", "Deli Recep"),
            chat("0a1b2c3d:c2", "Varyemez Temel"),
            chat("9f8e7d6c:c3", "Uzun Temel"),
        ];
        let nick = |h: &str| text(&resolve(&list, h).unwrap(), "nickname").to_string();
        assert_eq!(nick("0a1b2c3d:c1"), "Deli Recep");
        assert_eq!(nick("deli recep"), "Deli Recep");
        assert_eq!(nick("Recep"), "Deli Recep");
        assert_eq!(nick("9f8e7"), "Uzun Temel");
        assert_eq!(nick("c2"), "Varyemez Temel");
        let amb = resolve(&list, "Temel").unwrap_err();
        assert_eq!((amb.code.as_str(), amb.exit), ("ambiguous", 4));
        assert!(
            amb.message.contains("Varyemez Temel (0a1b2c3d:c2)")
                && amb.message.contains("Uzun Temel (9f8e7d6c:c3)"),
            "{}",
            amb.message
        );
        let none = resolve(&list, "Nobody").unwrap_err();
        assert_eq!((none.code.as_str(), none.exit), ("no-chat", 4));
        assert_eq!(none.message, "no chat named Nobody");
        assert_eq!(resolve(&list, " ").unwrap_err().exit, 2);
    }

    #[test]
    fn v2s_table_pads_all_but_the_last_column() {
        let rows = vec![
            vec!["CHAT".into(), "STATE".into(), "TITLE".into()],
            vec!["Deli Recep".into(), "idle".into(), String::new()],
            vec![Paint(true).bold("Uzun"), "working".into(), "x".into()],
        ];
        assert_eq!(
            table(&rows),
            "CHAT        STATE    TITLE\nDeli Recep  idle\n\u{1b}[1mUzun\u{1b}[22m        working  x\n"
        );
    }

    #[test]
    fn items_render_as_v2_did() {
        let p = Paint(false);
        let tool = json!({"kind": "tool", "title": "Edit src/x.js", "status": "completed",
            "changes": [{"path": "/p/proj/src/x.js", "added": 2, "removed": 1}]});
        assert_eq!(
            render_item(&tool, "Recep", p),
            "• Edit src/x.js · done\n  +2 −1 /p/proj/src/x.js"
        );
        assert_eq!(
            render_item(&json!({"kind": "user", "text": "Run the tests"}), "R", p),
            "› Run the tests"
        );
        assert_eq!(
            render_item(
                &json!({"kind": "agent", "text": "All tests pass."}),
                "Deli Recep",
                p
            ),
            "Deli Recep: All tests pass."
        );
        let card = json!({"kind": "permission", "id": "p1", "title": "Run rm -rf build",
            "detail": "rm -rf build", "options": [
                {"id": "once", "label": "Allow", "kind": "allow_once"},
                {"id": "no", "label": "Reject", "kind": "reject_once"}]});
        assert_eq!(
            render_item(&card, "R", p),
            "? Run rm -rf build · waiting\n  rm -rf build\n  [once] Allow (allow_once)\n  [no] Reject (reject_once)\n  card p1"
        );
    }

    #[test]
    fn a_v3_chat_row_gets_v2s_fields() {
        let row = chat_row(json!({"key": "h:1", "nickname": "N", "tool": "claude",
            "state": "permission", "title": "t"}));
        assert_eq!(
            (
                row.window.as_str(),
                row.tool_name.as_str(),
                row.account.as_str()
            ),
            ("", "claude", "")
        );
        assert!(row.waiting_permission && !row.auto_approve);
        assert_eq!(row.more.get("title"), Some(&json!("t")));
    }
}
