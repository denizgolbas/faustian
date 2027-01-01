//! The MCP servers every agent may be given, managed in one place (98k3ly; v2's
//! `extension/mcp.js`). Faustian finds the servers already set up on this computer and keeps the
//! ones added in Faustian, with the choices made about each (on or off, which accounts), and a
//! new chat gets the ones that apply to its account and folder ([`pick`]). A server the chat's
//! tool already reads by itself ([`native`]) is not given to it again.
//!
//! Where a server comes from, in the order a name found twice is settled (the first wins, as
//! v2's `SOURCES`): Faustian's own `faustian` server (`builtin`), the ones added in Faustian
//! (`faustian`, `<root>/mcp.json`'s `servers`), every `.mcp.json` from the chat's folder up to the
//! home (`mcpjson`), Claude's `~/.claude.json` (`claude`: its `mcpServers`, and each project's
//! `projects[folder].mcpServers` for that folder), Codex's `~/.codex/config.toml` (`codex`) and
//! Gemini's `~/.gemini/settings.json` (`gemini`).
//!
//! Only those files are opened ([`opened`] lists them): never a sign-in file (Claude's
//! `.credentials.json`, Codex's `auth.json`, Gemini's `oauth_creds.json`, OpenCode's
//! `auth.json`) nor the keychain. Of `~/.claude.json` only `mcpServers` and `projects` are read.
//!
//! The choices are in `<root>/mcp.json`, v2's own format (`{servers, choices}`, choices by
//! `<source>:<scope>:<name>`), so a v2 file is read as it is. Before v3 takes over v2's root (rule
//! R1, plan/08 §1), the root is another folder; while it has no `mcp.json` of its own, v2's
//! `~/.faustian/mcp.json` is read, and never written.
//!
//! A server's settings may carry keys (an `env` value, a header, a `${VAR}` filled from the
//! environment, a Codex `bearer_token_env_var`). They stay in the hub's memory and in the list a
//! chat's agent is given ([`entry`]). What anyone else is told ([`row`]) has the names of its
//! variables and headers, never their values, and its command or address with what looks like a
//! key hidden ([`shown_target`]).

use regex::Regex;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The file of the choices and the servers added in Faustian, in the data root (v2's name).
pub const FILE: &str = "mcp.json";

/// The largest settings file read, in bytes. `~/.claude.json` keeps every project's history
/// beside its servers, so it can be big; one bigger than this is not read.
const FILE_MAX: u64 = 32 << 20;

/// Where a server comes from, in the order a name given twice is settled (first wins).
pub const SOURCES: [&str; 6] = [
    "builtin", "faustian", "mcpjson", "claude", "codex", "gemini",
];

/// The name of Faustian's own server.
pub const BUILTIN_NAME: &str = "faustian";

/// The tools a server set up for one tool goes to until the user picks its accounts (v2's
/// `OWN_TOOLS`): a tool's own servers often only make sense in that tool. Servers of a project
/// or added in Faustian go to every account.
fn own_tools(source: &str) -> Option<&'static [&'static str]> {
    match source {
        "claude" => Some(&["claude"]),
        "codex" => Some(&["codex"]),
        "gemini" => Some(&["gemini", "antigravity"]),
        _ => None,
    }
}

/// How an agent reaches a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A command it runs, speaking on its standard input and output.
    Stdio,
    /// An address, streamable HTTP.
    Http,
    /// An address, server-sent events.
    Sse,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Stdio => "stdio",
            Kind::Http => "http",
            Kind::Sse => "sse",
        }
    }
}

/// A server as found, with the choices made about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub name: String,
    /// One of [`SOURCES`].
    pub source: &'static str,
    /// The folder it is for (a project's), or none for every folder.
    pub scope: Option<String>,
    /// The file it was found in (none for `builtin`).
    pub file: Option<PathBuf>,
    pub kind: Kind,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// Off where it was found (Codex's `enabled = false`).
    pub off: bool,
    /// The name its choices are kept under: `<source>:<scope>:<name>` (v2's `keyOf`).
    pub key: String,
    pub enabled: bool,
    /// The accounts picked for it; none: it goes as [`Server::tools`] says.
    pub accounts: Option<Vec<String>>,
    /// With no accounts picked: the tools it goes to; none: every tool.
    pub tools: Option<&'static [&'static str]>,
    /// It goes only to the chats it is given to (`onlyChats`, [`Chosen::on`]), never to a chat
    /// by itself. v2 does not read this choice.
    pub only_chats: bool,
}

/// A chat's own choices about the servers (`chat.mcpSet`), by key: those turned off for it
/// alone, and those that go only to the chats they are given to and were given to it. A key is
/// in one of them at most, and only while the chat's choice is not the server's own way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    pub off: Vec<String>,
    pub on: Vec<String>,
}

impl Chosen {
    /// Whether the chat takes `s`, as far as its own choices go.
    pub fn takes(&self, s: &Server) -> bool {
        !self.off.contains(&s.key) && (!s.only_chats || self.on.contains(&s.key))
    }

    /// Gives `key` to the chat (`on`) or turns it off for it, `only_chats` saying whether the
    /// server goes only to the chats it is given to; false when that was so already.
    pub fn set(&mut self, key: &str, on: bool, only_chats: bool) -> bool {
        let before = self.clone();
        self.off.retain(|k| k != key);
        self.on.retain(|k| k != key);
        match (on, only_chats) {
            (true, true) => self.on.push(key.to_string()),
            (false, false) => self.off.push(key.to_string()),
            _ => {}
        }
        *self != before
    }
}

/// An account, as far as its servers go.
#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub id: String,
    /// Its tool's id (`claude`, `codex`, …).
    pub tool: String,
    pub is_default: bool,
}

/// What an agent said it can connect to, besides a command (ACP's `mcpCapabilities`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Caps {
    pub http: bool,
    pub sse: bool,
}

/// Reads a file whole: none when it is not there, cannot be read, is not a plain file (after
/// links) or is bigger than [`FILE_MAX`].
pub fn read_file(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > FILE_MAX {
        return None;
    }
    std::fs::read(path).ok()
}

/// Where the files are: the user's home and the data root.
#[derive(Debug, Clone, Copy)]
pub struct Places<'a> {
    /// None: nothing of a home is read (only the root's file and the folders' `.mcp.json`).
    pub home: Option<&'a Path>,
    pub root: &'a Path,
}

impl Places<'_> {
    /// The choices' file: the root's; while it has none and the root is not v2's own
    /// (`~/.faustian`), v2's (read only, R1).
    fn choices_files(&self) -> Vec<PathBuf> {
        let own = self.root.join(FILE);
        let mut files = vec![own];
        if let Some(home) = self.home {
            let v2 = home.join(".faustian");
            if !same_file(self.root, &v2) && self.root != v2 {
                files.push(v2.join(FILE));
            }
        }
        files
    }
}

/// The files [`all`] may open for `folders`, in the order it opens them: the root's `mcp.json`
/// (or v2's, R1), each folder's `.mcp.json`, then `~/.claude.json`, `~/.codex/config.toml` and
/// `~/.gemini/settings.json`. Nothing else is ever read.
pub fn opened(places: &Places, folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = places.choices_files();
    files.extend(folders.iter().map(|f| f.join(".mcp.json")));
    if let Some(home) = places.home {
        files.push(home.join(".claude.json"));
        files.push(home.join(".codex").join("config.toml"));
        files.push(home.join(".gemini").join("settings.json"));
    }
    files
}

/// `${VAR}` and `${VAR:-default}` in a setting, filled from the environment as Claude does: a
/// variable that is not set takes the default, or nothing.
pub fn expand(value: &str, env: &dyn Fn(&str) -> Option<String>) -> String {
    static VAR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\}").expect("the pattern")
    });
    VAR.replace_all(value, |c: &regex::Captures| {
        env(&c[1]).unwrap_or_else(|| c.get(2).map_or_else(String::new, |d| d.as_str().into()))
    })
    .into_owned()
}

/// A value as JavaScript's `String()` says it: a string as it is, null as nothing.
fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Whether a value counts as given (JavaScript's truthiness).
fn given(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => true,
    }
}

/// A map's entries as strings, each filled from the environment when `fill`; anything but a
/// map is none.
fn string_map(
    map: &Value,
    fill: bool,
    env: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    map.as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| {
            let t = text_of(v);
            (k.clone(), if fill { expand(&t, env) } else { t })
        })
        .collect()
}

fn strings(v: &Value, fill: bool, env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|a| {
            let t = text_of(a);
            if fill { expand(&t, env) } else { t }
        })
        .collect()
}

/// A server with no choices yet.
#[allow(clippy::too_many_arguments)]
fn found(
    name: &str,
    source: &'static str,
    scope: Option<String>,
    file: Option<&Path>,
    kind: Kind,
    command: String,
    args: Vec<String>,
    env: Vec<(String, String)>,
    url: String,
    headers: Vec<(String, String)>,
    off: bool,
) -> Server {
    let stdio = kind == Kind::Stdio;
    Server {
        name: name.to_string(),
        source,
        scope,
        file: file.map(Path::to_path_buf),
        kind,
        command: if stdio { command } else { String::new() },
        args: if stdio { args } else { Vec::new() },
        env: if stdio { env } else { Vec::new() },
        url: if stdio { String::new() } else { url },
        headers: if stdio { Vec::new() } else { headers },
        off,
        key: String::new(),
        enabled: true,
        accounts: None,
        tools: None,
        only_chats: false,
    }
}

/// A server in the shape Claude and the `.mcp.json` files use.
fn from_claude(
    name: &str,
    s: &Value,
    source: &'static str,
    scope: Option<String>,
    file: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Server {
    let kind = match s["type"].as_str() {
        Some("http") => Kind::Http,
        Some("sse") => Kind::Sse,
        _ if given(&s["url"]) => Kind::Http,
        _ => Kind::Stdio,
    };
    found(
        name,
        source,
        scope,
        Some(file),
        kind,
        expand(&text_of(&s["command"]), env),
        strings(&s["args"], true, env),
        string_map(&s["env"], true, env),
        expand(&text_of(&s["url"]), env),
        string_map(&s["headers"], true, env),
        false,
    )
}

fn json_of(bytes: Option<Vec<u8>>) -> Option<Value> {
    serde_json::from_slice(&bytes?).ok()
}

/// Claude's own servers: the ones for every project, and the ones kept for a single project.
fn claude_servers(data: &Value, file: &Path, env: &dyn Fn(&str) -> Option<String>) -> Vec<Server> {
    let mut list: Vec<Server> = data["mcpServers"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(n, s)| from_claude(n, s, "claude", None, file, env))
        .collect();
    for (folder, project) in data["projects"].as_object().into_iter().flatten() {
        for (n, s) in project["mcpServers"].as_object().into_iter().flatten() {
            list.push(from_claude(n, s, "claude", Some(folder.clone()), file, env));
        }
    }
    list
}

/// A folder's `.mcp.json` servers, for that folder.
fn mcp_json_servers(
    data: &Value,
    folder: &Path,
    file: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Vec<Server> {
    let scope = folder.to_string_lossy().into_owned();
    data["mcpServers"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(n, s)| from_claude(n, s, "mcpjson", Some(scope.clone()), file, env))
        .collect()
}

/// Codex's servers, from its `config.toml` (`[mcp_servers.<name>]`). A file TOML cannot read
/// gives none.
fn codex_servers(text: &str, file: &Path, env: &dyn Fn(&str) -> Option<String>) -> Vec<Server> {
    let Ok(table) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let Ok(data) = serde_json::to_value(table) else {
        return Vec::new();
    };
    data["mcp_servers"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, s)| {
            let mut headers = string_map(&s["http_headers"], true, env);
            for (header, var) in s["env_http_headers"].as_object().into_iter().flatten() {
                let value = var.as_str().and_then(env).unwrap_or_default();
                headers.retain(|(h, _)| h != header);
                headers.push((header.clone(), value));
            }
            if let Some(var) = s["bearer_token_env_var"].as_str().filter(|v| !v.is_empty()) {
                let token = env(var).unwrap_or_default();
                headers.retain(|(h, _)| h != "Authorization");
                headers.push(("Authorization".into(), format!("Bearer {token}")));
            }
            let kind = if given(&s["url"]) {
                Kind::Http
            } else {
                Kind::Stdio
            };
            found(
                name,
                "codex",
                None,
                Some(file),
                kind,
                text_of(&s["command"]),
                strings(&s["args"], false, env),
                string_map(&s["env"], true, env),
                text_of(&s["url"]),
                headers,
                s["enabled"] == false,
            )
        })
        .collect()
}

/// Gemini's servers, from its `settings.json`: `httpUrl` is HTTP, `url` server-sent events.
fn gemini_servers(data: &Value, file: &Path, env: &dyn Fn(&str) -> Option<String>) -> Vec<Server> {
    data["mcpServers"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, s)| {
            let kind = if given(&s["httpUrl"]) {
                Kind::Http
            } else if given(&s["url"]) {
                Kind::Sse
            } else {
                Kind::Stdio
            };
            let url = if given(&s["httpUrl"]) {
                &s["httpUrl"]
            } else {
                &s["url"]
            };
            found(
                name,
                "gemini",
                None,
                Some(file),
                kind,
                expand(&text_of(&s["command"]), env),
                strings(&s["args"], true, env),
                string_map(&s["env"], true, env),
                expand(&text_of(url), env),
                string_map(&s["headers"], true, env),
                false,
            )
        })
        .collect()
}

/// The servers added in Faustian, as v2 keeps them (`{name, type, scope, command, args, env,
/// url, headers}`): taken as written, nothing filled in.
fn own_servers(data: &Value, file: &Path) -> Vec<Server> {
    let none = |_: &str| None;
    data["servers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let name = s["name"].as_str().filter(|n| !n.is_empty())?;
            let kind = match s["type"].as_str() {
                Some("http") => Kind::Http,
                Some("sse") => Kind::Sse,
                Some("stdio") => Kind::Stdio,
                _ if given(&s["url"]) => Kind::Http,
                _ => Kind::Stdio,
            };
            Some(found(
                name,
                "faustian",
                s["scope"]
                    .as_str()
                    .filter(|x| !x.is_empty())
                    .map(Into::into),
                Some(file),
                kind,
                text_of(&s["command"]),
                strings(&s["args"], false, &none),
                string_map(&s["env"], false, &none),
                text_of(&s["url"]),
                string_map(&s["headers"], false, &none),
                false,
            ))
        })
        .collect()
}

/// The name a server's choices are kept under.
pub fn key_of(source: &str, scope: Option<&str>, name: &str) -> String {
    format!("{source}:{}:{name}", scope.unwrap_or(""))
}

/// The choices' file as read: its servers and choices (v2's `load`), and which file it was.
fn load(places: &Places, read: &dyn Fn(&Path) -> Option<Vec<u8>>) -> (Value, PathBuf) {
    let files = places.choices_files();
    // The first file that is there is the one, even when it cannot be read as JSON.
    let (bytes, file) = files
        .iter()
        .find_map(|f| read(f).map(|b| (b, f.clone())))
        .unwrap_or_else(|| (Vec::new(), files[0].clone()));
    let data: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let servers = data
        .get("servers")
        .filter(|s| s.is_array())
        .cloned()
        .unwrap_or(json!([]));
    let choices = data
        .get("choices")
        .filter(|c| c.is_object())
        .cloned()
        .unwrap_or(json!({}));
    (json!({"servers": servers, "choices": choices}), file)
}

/// Every server Faustian knows of, found on the computer and added in Faustian, with the choices
/// made about each (v2's `all`), in [`SOURCES`]' order. Project servers are looked for in
/// `folders`. `read` opens a file ([`read_file`]); `env` is the environment.
pub fn all(
    places: &Places,
    folders: &[PathBuf],
    read: &dyn Fn(&Path) -> Option<Vec<u8>>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Vec<Server> {
    let (data, file) = load(places, read);
    let mut list = vec![found(
        BUILTIN_NAME,
        "builtin",
        None,
        None,
        Kind::Stdio,
        String::new(),
        Vec::new(),
        Vec::new(),
        String::new(),
        Vec::new(),
        false,
    )];
    list.extend(own_servers(&data, &file));
    let mut seen: Vec<&PathBuf> = Vec::new();
    for folder in folders {
        if seen.contains(&folder) {
            continue;
        }
        seen.push(folder);
        let f = folder.join(".mcp.json");
        if let Some(d) = json_of(read(&f)) {
            list.extend(mcp_json_servers(&d, folder, &f, env));
        }
    }
    if let Some(home) = places.home {
        let f = home.join(".claude.json");
        if let Some(d) = json_of(read(&f)) {
            list.extend(claude_servers(&d, &f, env));
        }
        let f = home.join(".codex").join("config.toml");
        if let Some(text) = read(&f).and_then(|b| String::from_utf8(b).ok()) {
            list.extend(codex_servers(&text, &f, env));
        }
        let f = home.join(".gemini").join("settings.json");
        if let Some(d) = json_of(read(&f)) {
            list.extend(gemini_servers(&d, &f, env));
        }
    }
    for s in &mut list {
        s.key = key_of(s.source, s.scope.as_deref(), &s.name);
        let choice = &data["choices"][&s.key];
        s.enabled = choice["enabled"].as_bool().unwrap_or(!s.off);
        s.only_chats = choice["onlyChats"] == true;
        s.accounts = choice["accounts"].as_array().map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        });
        s.tools = if s.accounts.is_some() {
            None
        } else {
            own_tools(s.source)
        };
    }
    list
}

/// Whether an account gets a server: the accounts picked for it, or else the tools it is for.
pub fn gets(s: &Server, account: &Account) -> bool {
    match (&s.accounts, s.tools) {
        (Some(ids), _) => ids.contains(&account.id),
        (None, Some(tools)) => tools.contains(&account.tool.as_str()),
        (None, None) => true,
    }
}

/// Whether two paths are one file or folder (after links); false when either is not there.
fn same_file(a: &Path, b: &Path) -> bool {
    matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

/// The sources an account's tool already reads by itself, so they are not given to it twice
/// (v2's `nativeMcp`). An account's folder is its tool's home (`CLAUDE_CONFIG_DIR`,
/// `CODEX_HOME`, `GEMINI_CLI_HOME`), so a source is its own when its folder's file is the
/// home's: Claude Code reads `<folder>/.claude.json`, Codex `<folder>/config.toml`, Gemini
/// `<folder>/.gemini/settings.json`. Antigravity has no folder and reads Gemini's settings; the
/// default Gemini account reads the home's.
pub fn native(account: &Account, folder: Option<&Path>, home: Option<&Path>) -> Vec<&'static str> {
    let Some(home) = home else {
        return if account.tool == "antigravity" {
            vec!["gemini"]
        } else {
            Vec::new()
        };
    };
    let mine = |file: &str, home_file: PathBuf| {
        folder.is_some_and(|f| same_file(&f.join(file), &home_file))
    };
    let mut list = Vec::new();
    match account.tool.as_str() {
        "claude" if mine(".claude.json", home.join(".claude.json")) => list.push("claude"),
        "codex" if mine("config.toml", home.join(".codex").join("config.toml")) => {
            list.push("codex");
        }
        "gemini"
            if account.is_default
                || mine(
                    ".gemini/settings.json",
                    home.join(".gemini").join("settings.json"),
                ) =>
        {
            list.push("gemini");
        }
        "antigravity" => list.push("gemini"),
        _ => {}
    }
    list
}

/// Whether a server's command can be found: an absolute path that is there, a relative one
/// inside `cwd`, or a name in `dirs` (on Windows with a program's extension too). A server whose
/// command is missing would only fail to start.
pub fn command_found(s: &Server, cwd: Option<&Path>, dirs: &[PathBuf]) -> bool {
    if s.kind != Kind::Stdio {
        return true;
    }
    let cmd = s.command.as_str();
    if cmd.is_empty() {
        return false;
    }
    let p = Path::new(cmd);
    if p.is_absolute() {
        return p.exists();
    }
    if cmd.contains(['/', '\\']) {
        return cwd.is_some_and(|c| c.join(cmd).exists());
    }
    let names: Vec<String> = if cfg!(windows) {
        ["", ".exe", ".cmd", ".bat", ".com"]
            .iter()
            .map(|x| format!("{cmd}{x}"))
            .collect()
    } else {
        vec![cmd.to_string()]
    };
    dirs.iter()
        .any(|d| names.iter().any(|n| d.join(n).is_file()))
}

/// Whether `folder` is `scope` or inside it.
pub fn within(folder: &Path, scope: &Path) -> bool {
    folder.starts_with(scope)
}

/// The folders a chat in `cwd` looks for `.mcp.json` in: `cwd` and each folder above it, up to
/// (not with) the home and the top of the disk.
pub fn folders_up(cwd: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let mut list = Vec::new();
    let mut dir = Some(cwd);
    while let Some(d) = dir {
        let parent = d.parent();
        if Some(d) == home || parent.is_none() {
            break;
        }
        list.push(d.to_path_buf());
        dir = parent;
    }
    list
}

/// What a chat is given, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    /// Faustian's own server: the chat's own entry, with its token, goes here.
    Builtin,
    /// A server, in the shape the agent protocol takes ([`entry`]).
    Server { name: String, entry: Value },
}

/// What [`pick`] gives a chat, and the servers it left out because their command was missing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Given {
    pub picks: Vec<Pick>,
    pub skipped: Vec<String>,
}

impl Given {
    /// The names given, in order (`builtin` as [`BUILTIN_NAME`]): what the log says.
    pub fn names(&self) -> Vec<&str> {
        self.picks
            .iter()
            .map(|p| match p {
                Pick::Builtin => BUILTIN_NAME,
                Pick::Server { name, .. } => name.as_str(),
            })
            .collect()
    }
}

/// How a server stands for a chat ([`stand`]): given to it, or why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    Given,
    /// Its tool reads its source by itself: not Faustian's to give (nor to take away).
    Native,
    /// Turned off for every chat (the Settings).
    Off,
    /// One of the same name came first.
    Same,
    /// For another project's folder.
    Elsewhere,
    /// Not for the chat's account.
    Account,
    /// Turned off for this chat, or one that goes only to the chats it is given to and was not
    /// given to it ([`Chosen::takes`]).
    Chat,
    /// An address its agent does not connect to.
    Unusable,
    /// Its command is not found.
    Missing,
}

impl Stand {
    /// Its word in `chat.mcp`'s rows.
    pub fn word(self) -> &'static str {
        match self {
            Stand::Given => "given",
            Stand::Native => "native",
            Stand::Off => "off",
            Stand::Same => "same",
            Stand::Elsewhere => "elsewhere",
            Stand::Account => "account",
            Stand::Chat => "chat",
            Stand::Unusable => "unusable",
            Stand::Missing => "missing",
        }
    }
}

/// How `s` stands for a new chat of `account` in `cwd` ([`pick`]'s rules, in its order), `names`
/// being those given before it.
#[allow(clippy::too_many_arguments)]
pub fn stand(
    s: &Server,
    account: &Account,
    cwd: &Path,
    caps: Caps,
    native: &[&str],
    dirs: &[PathBuf],
    chosen: &Chosen,
    names: &[&str],
) -> Stand {
    if native.contains(&s.source) {
        return Stand::Native;
    }
    if !s.enabled {
        return Stand::Off;
    }
    if names.contains(&s.name.as_str()) {
        return Stand::Same;
    }
    if s.scope
        .as_deref()
        .is_some_and(|scope| !within(cwd, Path::new(scope)))
    {
        return Stand::Elsewhere;
    }
    if !gets(s, account) {
        return Stand::Account;
    }
    if !chosen.takes(s) {
        return Stand::Chat;
    }
    if s.source == "builtin" {
        return Stand::Given;
    }
    let unusable = match s.kind {
        Kind::Http => !caps.http || s.url.is_empty(),
        Kind::Sse => !caps.sse || s.url.is_empty(),
        Kind::Stdio => s.command.is_empty(),
    };
    if unusable {
        return Stand::Unusable;
    }
    if !command_found(s, Some(cwd), dirs) {
        return Stand::Missing;
    }
    Stand::Given
}

/// The servers to give a new chat of `account` in `cwd` (v2's `forSession`), from `servers`
/// ([`all`] for [`folders_up`]): each turned on, the first of its name, not from a source its
/// tool reads by itself (`native`), for the chat's folder, going to its account, taken by the
/// chat (`chosen`, [`Chosen::takes`]), of a kind its agent connects to (`caps`), and with its
/// command found in `dirs` ([`stand`]).
pub fn pick(
    servers: &[Server],
    account: &Account,
    cwd: &Path,
    caps: Caps,
    native: &[&str],
    dirs: &[PathBuf],
    chosen: &Chosen,
) -> Given {
    let mut given = Given::default();
    let mut names: Vec<&str> = Vec::new();
    for s in servers {
        match stand(s, account, cwd, caps, native, dirs, chosen, &names) {
            Stand::Given => {}
            Stand::Missing => {
                given.skipped.push(s.name.clone());
                continue;
            }
            _ => continue,
        }
        names.push(&s.name);
        given.picks.push(if s.source == "builtin" {
            Pick::Builtin
        } else {
            Pick::Server {
                name: s.name.clone(),
                entry: entry(s),
            }
        });
    }
    given
}

/// The servers as a chat of `account` in `cwd` sees them (`chat.mcp`): each found for its
/// folder, how it stands ([`stand`]: `status`), whether the chat takes it (`on`, its own
/// choice) and whether it goes only to the chats it is given to (`onlyChats`); its name, source
/// and shown target, never a key's value. One for another project's folder is left out.
#[allow(clippy::too_many_arguments)]
pub fn chat_rows(
    servers: &[Server],
    account: &Account,
    cwd: &Path,
    caps: Caps,
    native: &[&str],
    dirs: &[PathBuf],
    chosen: &Chosen,
    home: Option<&Path>,
) -> Vec<Value> {
    let mut names: Vec<&str> = Vec::new();
    let mut rows = Vec::new();
    for s in servers {
        let st = stand(s, account, cwd, caps, native, dirs, chosen, &names);
        if st == Stand::Elsewhere {
            continue;
        }
        if st == Stand::Given {
            names.push(&s.name);
        }
        let target = if s.source == "builtin" {
            String::new()
        } else {
            shown_target(s)
        };
        let mut r = json!({
            "key": s.key,
            "name": s.name,
            "source": s.source,
            "type": s.kind.word(),
            "target": target,
            "onlyChats": s.only_chats,
            "on": chosen.takes(s),
            "status": st.word(),
        });
        if let Some(scope) = &s.scope {
            r["scope"] = json!(shown_path(scope, home));
        }
        rows.push(r);
    }
    rows
}

/// A server as a chat is given it (ACP's `mcpServers`): with its keys. It goes to the agent only.
pub fn entry(s: &Server) -> Value {
    let pairs = |list: &[(String, String)]| -> Vec<Value> {
        list.iter()
            .map(|(name, value)| json!({"name": name, "value": value}))
            .collect()
    };
    match s.kind {
        Kind::Stdio => json!({"name": s.name, "command": s.command, "args": s.args,
            "env": pairs(&s.env)}),
        k => json!({"type": k.word(), "name": s.name, "url": s.url,
            "headers": pairs(&s.headers)}),
    }
}

/// What is shown in place of something that looks like a key.
pub const HIDDEN: &str = "••••";

/// Whether a word looks like a key: a known token's start, or a long run of a key's letters.
fn looks_secret(a: &str) -> bool {
    const STARTS: [&str; 5] = ["sk-", "ghp_", "gho_", "xox", "eyJ"];
    STARTS.iter().any(|s| a.starts_with(s))
        || (a.chars().count() >= 24
            && a.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '=' | '+')))
}

/// Whether a name says a key follows it (`--token`, `API_KEY`, …).
fn names_secret(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["token", "key", "secret", "password"]
        .iter()
        .any(|w| n.ends_with(w))
}

/// An address as it is shown: its scheme, host and path, no user, query or fragment, and a part
/// of its path that looks like a key hidden. One that cannot be read is hidden whole.
pub fn shown_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return if url.is_empty() {
            String::new()
        } else {
            HIDDEN.into()
        };
    };
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = authority.rsplit('@').next().unwrap_or("");
    if host.is_empty() || scheme.is_empty() {
        return HIDDEN.into();
    }
    let path = if path.is_empty() { "/" } else { path };
    let path: Vec<&str> = path
        .split('/')
        .map(|p| if looks_secret(p) { HIDDEN } else { p })
        .collect();
    format!("{}://{host}{}", scheme.to_ascii_lowercase(), path.join("/"))
}

/// A server's command or address as anyone but its agent is shown it (v2's `shownTarget`): an
/// address by [`shown_url`]; a command with each word that looks like a key, or follows a word
/// naming one, hidden, a `name=value` naming a key with its value hidden, and an address in it by
/// [`shown_url`].
pub fn shown_target(s: &Server) -> String {
    if s.kind != Kind::Stdio {
        return shown_url(&s.url);
    }
    let words: Vec<&str> = std::iter::once(s.command.as_str())
        .chain(s.args.iter().map(String::as_str))
        .collect();
    words
        .iter()
        .enumerate()
        .map(|(i, a)| {
            if looks_secret(a) || (i > 0 && names_secret(words[i - 1])) {
                return HIDDEN.to_string();
            }
            if a.contains("://") {
                return shown_url(a);
            }
            if let Some((name, _)) = a.split_once('=')
                && names_secret(name)
            {
                return format!("{name}={HIDDEN}");
            }
            (*a).to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A path as it is shown: the home as `~`.
fn shown_path(p: &str, home: Option<&Path>) -> String {
    if let Some(h) = home.map(|h| h.to_string_lossy().into_owned())
        && !h.is_empty()
        && let Some(rest) = p.strip_prefix(&h)
        && (rest.is_empty() || rest.starts_with(['/', '\\']))
    {
        return format!("~{rest}");
    }
    p.to_string()
}

/// A server as `mcpServers.list` gives it: never a key's value. `allowed`: the accounts that get
/// it; `native`: those whose tool reads it by itself; `missing`: its command is not found.
pub fn row(
    s: &Server,
    accounts: &[(Account, Vec<&'static str>)],
    dirs: &[PathBuf],
    home: Option<&Path>,
) -> Value {
    let ids = |f: &dyn Fn(&Account, &[&'static str]) -> bool| -> Vec<&str> {
        accounts
            .iter()
            .filter(|(a, n)| f(a, n))
            .map(|(a, _)| a.id.as_str())
            .collect()
    };
    fn keys(list: &[(String, String)]) -> Vec<&str> {
        list.iter().map(|(k, _)| k.as_str()).collect()
    }
    let mut r = Map::new();
    r.insert("key".into(), json!(s.key));
    r.insert("name".into(), json!(s.name));
    r.insert("source".into(), json!(s.source));
    r.insert(
        "scope".into(),
        json!(s.scope.as_deref().map(|x| shown_path(x, home))),
    );
    r.insert("type".into(), json!(s.kind.word()));
    let target = if s.source == "builtin" {
        String::new()
    } else {
        shown_target(s)
    };
    r.insert("target".into(), json!(target));
    r.insert("envKeys".into(), json!(keys(&s.env)));
    r.insert("headerKeys".into(), json!(keys(&s.headers)));
    r.insert("enabled".into(), json!(s.enabled));
    r.insert("onlyChats".into(), json!(s.only_chats));
    r.insert("accounts".into(), json!(s.accounts));
    r.insert("allowed".into(), json!(ids(&|a, _| gets(s, a))));
    r.insert("native".into(), json!(ids(&|_, n| n.contains(&s.source))));
    let missing =
        s.source != "builtin" && !command_found(s, s.scope.as_deref().map(Path::new), dirs);
    r.insert("missing".into(), json!(missing));
    let file = s
        .file
        .as_ref()
        .map(|f| shown_path(&f.to_string_lossy(), home));
    r.insert("file".into(), json!(file.unwrap_or_default()));
    Value::Object(r)
}

/// The choices' file as a write starts from it (v2's `load` before its `save`): the root's, or
/// v2's while the root has none (R1: its content is then written to the root's, and v2's is
/// left as it is). Err: the file that is there cannot be read as settings, so it is not written
/// over.
pub fn for_write(
    places: &Places,
    read: &dyn Fn(&Path) -> Option<Vec<u8>>,
) -> Result<Value, PathBuf> {
    let files = places.choices_files();
    let Some((bytes, file)) = files.iter().find_map(|f| read(f).map(|b| (b, f.clone()))) else {
        return Ok(json!({"servers": [], "choices": {}}));
    };
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(_)) => Ok(load(places, read).0),
        _ => Err(file),
    }
}

/// The choices' file's text as written (v2's `JSON.stringify(data, null, 2)`).
pub fn file_text(data: &Value) -> Vec<u8> {
    let mut text = serde_json::to_vec_pretty(data).unwrap_or_default();
    text.push(b'\n');
    text
}

/// Whether the choices say server `key` goes only to the chats it is given to (`onlyChats`).
pub fn only_chats(places: &Places, read: &dyn Fn(&Path) -> Option<Vec<u8>>, key: &str) -> bool {
    load(places, read).0["choices"][key]["onlyChats"] == true
}

/// Whether `key` is a server's key ([`key_of`]): a known source, a scope (or none) and a name.
pub fn is_key(key: &str) -> bool {
    let Some((source, rest)) = key.split_once(':') else {
        return false;
    };
    let Some((_, name)) = rest.rsplit_once(':') else {
        return false;
    };
    SOURCES.contains(&source) && !name.is_empty()
}

/// Keeps a choice about a server (v2's `choose`): on or off, the accounts that get it
/// (`Some(None)`: back to its source's tools), and whether it goes only to the chats it is
/// given to (`onlyChats`, not v2's). What is not given stays as it was.
pub fn choose(
    data: &mut Value,
    key: &str,
    enabled: Option<bool>,
    accounts: Option<Option<Vec<String>>>,
    only_chats: Option<bool>,
) {
    if !data["choices"].is_object() {
        data["choices"] = json!({});
    }
    let choice = &mut data["choices"][key];
    if !choice.is_object() {
        *choice = json!({});
    }
    if let Some(on) = enabled {
        choice["enabled"] = json!(on);
    }
    if let Some(ids) = accounts {
        choice["accounts"] = json!(ids);
    }
    if let Some(only) = only_chats {
        choice["onlyChats"] = json!(only);
    }
}

/// Why a server cannot be added ([`added`]): a refusal's code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// Its name is not letters, digits, `_`, `.` and `-` (v2's `/^[\w.-]+$/`).
    Name,
    /// A command server with no command.
    Command,
    /// An address server whose address is not http(s).
    Url,
    /// A folder that is not a whole path.
    Scope,
}

impl Unfit {
    pub fn code(self) -> &'static str {
        match self {
            Unfit::Name => "mcp_bad_name",
            Unfit::Command => "mcp_no_command",
            Unfit::Url => "mcp_bad_url",
            Unfit::Scope => "mcp_bad_scope",
        }
    }
}

/// A server to add, as v2 keeps it (`{name, type, scope, command, args, env, url, headers}`),
/// from what was asked: a command's settings or an address's, never both.
pub fn added(server: &Map<String, Value>) -> Result<Value, Unfit> {
    let text = |k: &str| {
        server
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let name = text("name");
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        return Err(Unfit::Name);
    }
    let scope = match server
        .get("scope")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        Some(s) if !Path::new(s).is_absolute() => return Err(Unfit::Scope),
        s => s.map(str::to_string),
    };
    let kind = server
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("stdio");
    // `[{name, value}]` as asked (ACP's shape), kept as v2 keeps them: name to value.
    let pairs = |k: &str| -> Value {
        Value::Object(
            server
                .get(k)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|p| {
                    let name = p["name"]
                        .as_str()
                        .map(str::trim)
                        .filter(|n| !n.is_empty())?;
                    Some((name.to_string(), json!(p["value"].as_str()?)))
                })
                .collect(),
        )
    };
    if kind == "stdio" {
        let command = text("command");
        if command.is_empty() {
            return Err(Unfit::Command);
        }
        let args: Vec<&str> = server
            .get("args")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        return Ok(
            json!({"name": name, "type": "stdio", "scope": scope, "command": command,
            "args": args, "env": pairs("env"), "url": "", "headers": {}}),
        );
    }
    let url = text("url");
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(Unfit::Url);
    }
    Ok(
        json!({"name": name, "type": kind, "scope": scope, "command": "", "args": [], "env": {},
        "url": url, "headers": pairs("headers")}),
    )
}

/// The key of a server added in Faustian ([`added`]'s shape).
fn own_key(s: &Value) -> String {
    key_of(
        "faustian",
        s["scope"].as_str().filter(|x| !x.is_empty()),
        s["name"].as_str().unwrap_or(""),
    )
}

/// Adds a server ([`added`]), in place of one of the same name and folder (v2's `add`): its key.
pub fn add(data: &mut Value, server: Value) -> String {
    let key = own_key(&server);
    let mut list: Vec<Value> = data["servers"].as_array().cloned().unwrap_or_default();
    list.retain(|s| own_key(s) != key);
    list.push(server);
    data["servers"] = Value::Array(list);
    key
}

/// Takes away a server added in Faustian and the choices made about it (v2's `remove`). False:
/// there was none of that key.
pub fn remove(data: &mut Value, key: &str) -> bool {
    let mut list: Vec<Value> = data["servers"].as_array().cloned().unwrap_or_default();
    let had = list.len();
    list.retain(|s| own_key(s) != key);
    let gone = list.len() != had;
    data["servers"] = Value::Array(list);
    if let Some(c) = data["choices"].as_object_mut() {
        c.remove(key);
    }
    gone
}

/// Why a server added in Faustian is not changed in place ([`edited`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unchanged {
    /// No server added in Faustian has that key.
    NotThere,
    /// Nothing to change was given.
    Nothing,
    /// What it would be cannot be added ([`added`]).
    Unfit(Unfit),
}

/// What `mcpServers.edit` may change.
const EDITS: [&str; 7] = [
    "command",
    "args",
    "env",
    "unsetEnv",
    "url",
    "headers",
    "unsetHeaders",
];

/// Server `key` added in Faustian as `args` change it (`mcpServers.edit`, 98k3ly): what is given
/// is set and what is not stays; `env` and `headers` set those named and keep the others (a
/// value never comes back to anyone, so one not named keeps its value); `unsetEnv` and
/// `unsetHeaders` take those named away. Its name, folder and kind stay. In [`added`]'s shape and
/// through its checks, to [`add`] in place of the old one.
pub fn edited(data: &Value, key: &str, args: &Map<String, Value>) -> Result<Value, Unchanged> {
    let old = data["servers"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| own_key(s) == key)
        .ok_or(Unchanged::NotThere)?;
    if !EDITS.iter().any(|f| args.contains_key(*f)) {
        return Err(Unchanged::Nothing);
    }
    let mut asked = Map::new();
    for f in ["name", "scope", "command", "args", "url"] {
        if let Some(v) = args
            .get(f)
            .filter(|_| f != "name" && f != "scope")
            .or(old.get(f))
        {
            asked.insert(f.into(), v.clone());
        }
    }
    // Its kind as it was read ([`own_servers`]): said, or an address when it has one.
    let kind = match old["type"].as_str() {
        Some(k @ ("stdio" | "http" | "sse")) => k,
        _ if given(&old["url"]) => "http",
        _ => "stdio",
    };
    asked.insert("type".into(), json!(kind));
    for (field, unset) in [("env", "unsetEnv"), ("headers", "unsetHeaders")] {
        let mut kept: Map<String, Value> = old[field]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, v)| v.is_string())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for p in args
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let (Some(name), Some(value)) = (
                p["name"].as_str().map(str::trim).filter(|n| !n.is_empty()),
                p["value"].as_str(),
            ) {
                kept.insert(name.to_string(), json!(value));
            }
        }
        for name in args
            .get(unset)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            kept.remove(name.trim());
        }
        let pairs: Vec<Value> = kept
            .into_iter()
            .map(|(name, value)| json!({"name": name, "value": value}))
            .collect();
        asked.insert(field.into(), Value::Array(pairs));
    }
    added(&asked).map_err(Unchanged::Unfit)
}

/// A server to add ([`added`]'s shape) as anyone but its agent is shown it: its name, folder,
/// kind and target ([`shown_target`]), and the names of its variables and headers, never a value
/// (what an owner card says it would add).
pub fn shown(server: &Value, home: Option<&Path>) -> Value {
    let found = own_servers(&json!({"servers": [server]}), Path::new(""));
    let Some(s) = found.first() else {
        return json!({});
    };
    let names = |list: &[(String, String)]| -> Vec<String> {
        list.iter().map(|(k, _)| k.clone()).collect()
    };
    json!({"name": s.name, "scope": s.scope.as_deref().map(|x| shown_path(x, home)),
        "type": s.kind.word(), "target": shown_target(s), "envKeys": names(&s.env),
        "headerKeys": names(&s.headers)})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    fn no_env(_: &str) -> Option<String> {
        None
    }

    fn files(map: &[(&Path, &str)]) -> HashMap<PathBuf, Vec<u8>> {
        map.iter()
            .map(|(p, t)| (p.to_path_buf(), t.as_bytes().to_vec()))
            .collect()
    }

    fn account(id: &str, tool: &str) -> Account {
        Account {
            id: id.into(),
            tool: tool.into(),
            is_default: false,
        }
    }

    #[test]
    fn a_setting_is_filled_from_the_environment_as_claude_fills_it() {
        let env = |k: &str| match k {
            "TOKEN" => Some("t1".to_string()),
            "EMPTY" => Some(String::new()),
            _ => None,
        };
        assert_eq!(expand("a ${TOKEN} b", &env), "a t1 b");
        assert_eq!(expand("${NONE:-fallback}", &env), "fallback");
        assert_eq!(expand("${NONE}", &env), "");
        // Set but empty is empty, not the default (v2's `??`).
        assert_eq!(expand("${EMPTY:-x}", &env), "");
        assert_eq!(expand("$TOKEN ${1BAD}", &env), "$TOKEN ${1BAD}");
    }

    #[test]
    fn a_name_found_twice_goes_as_the_first_source_says() {
        let home = Path::new("/h");
        let root = Path::new("/h/.faustian-preview");
        let work = Path::new("/h/w");
        let data = files(&[
            (
                &root.join("mcp.json"),
                r#"{"servers": [{"name": "same", "type": "stdio", "command": "own"}]}"#,
            ),
            (
                &work.join(".mcp.json"),
                r#"{"mcpServers": {"same": {"command": "proj"}, "proj": {"command": "p"}}}"#,
            ),
            (
                &home.join(".claude.json"),
                r#"{"mcpServers": {"same": {"command": "claude"}, "cl": {"url": "https://c/x"}},
                    "projects": {"/h/w": {"mcpServers": {"pc": {"command": "pc"}}}}}"#,
            ),
            (
                &home.join(".codex").join("config.toml"),
                "[mcp_servers.same]\ncommand = \"codex\"\n[mcp_servers.cx]\ncommand = \"cx\"\nenabled = false\n",
            ),
            (
                &home.join(".gemini").join("settings.json"),
                r#"{"mcpServers": {"same": {"command": "gemini"}, "g": {"url": "https://g/sse"},
                    "gh": {"httpUrl": "https://g/http"}}}"#,
            ),
        ]);
        let read = |p: &Path| data.get(p).cloned();
        let places = Places {
            home: Some(home),
            root,
        };
        let list = all(&places, &[work.to_path_buf()], &read, &no_env);
        let keys: Vec<&str> = list.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "builtin::faustian",
                "faustian::same",
                "mcpjson:/h/w:same",
                "mcpjson:/h/w:proj",
                "claude::same",
                "claude::cl",
                "claude:/h/w:pc",
                "codex::same",
                "codex::cx",
                "gemini::same",
                "gemini::g",
                "gemini::gh",
            ]
        );
        let kind = |k: &str| list.iter().find(|s| s.key == k).unwrap().kind;
        assert_eq!(kind("claude::cl"), Kind::Http);
        assert_eq!(kind("gemini::g"), Kind::Sse);
        assert_eq!(kind("gemini::gh"), Kind::Http);
        let cx = list.iter().find(|s| s.key == "codex::cx").unwrap();
        assert!(cx.off && !cx.enabled, "Codex's enabled = false is off");
        // Who gets what with no accounts picked: a tool's own servers that tool only.
        let tools = |k: &str| list.iter().find(|s| s.key == k).unwrap().tools;
        assert_eq!(tools("claude::same"), Some(&["claude"][..]));
        assert_eq!(tools("codex::same"), Some(&["codex"][..]));
        assert_eq!(tools("gemini::same"), Some(&["gemini", "antigravity"][..]));
        assert_eq!(tools("faustian::same"), None);
        assert_eq!(tools("mcpjson:/h/w:same"), None);

        // A Claude chat in /h/w gets the first "same" (Faustian's) and each other name once.
        let bin = tempfile::tempdir().unwrap();
        for c in ["own", "proj", "p", "claude", "pc"] {
            std::fs::write(bin.path().join(c), "").unwrap();
        }
        let caps = Caps {
            http: true,
            sse: true,
        };
        let claude = account("claude-a", "claude");
        let dirs = [bin.path().to_path_buf()];
        let given = pick(&list, &claude, work, caps, &[], &dirs, &Chosen::default());
        assert_eq!(given.names(), ["faustian", "same", "proj", "cl", "pc"]);
        assert!(given.skipped.is_empty());
        let Pick::Server { entry, .. } = &given.picks[1] else {
            panic!("{:?}", given.picks);
        };
        assert_eq!(entry["command"], "own");
        // With no command found, each is left out and said, and the next of its name tried.
        let bare = pick(&list, &claude, work, caps, &[], &[], &Chosen::default());
        assert_eq!(bare.names(), ["faustian", "cl"]);
        assert_eq!(bare.skipped, ["same", "same", "proj", "same", "pc"]);
        // A Gemini account gets Gemini's, with an SSE address only when its agent takes one.
        let gemini = account("gemini-a", "gemini");
        let g = pick(
            &list,
            &gemini,
            work,
            Caps::default(),
            &[],
            &dirs,
            &Chosen::default(),
        );
        assert_eq!(g.names(), ["faustian", "same", "proj"]);
        let g = pick(&list, &gemini, work, caps, &[], &dirs, &Chosen::default());
        assert_eq!(g.names(), ["faustian", "same", "proj", "g", "gh"]);
    }

    #[test]
    fn the_choices_say_on_or_off_and_which_accounts() {
        let root = Path::new("/r");
        let data = files(&[(
            &root.join("mcp.json"),
            r#"{"servers": [{"name": "a", "type": "http", "url": "https://a/"},
                            {"name": "b", "type": "http", "url": "https://b/"},
                            {"name": "c", "type": "http", "url": "https://c/"}],
                "choices": {"faustian::a": {"enabled": false},
                            "faustian::b": {"accounts": ["claude-x"]},
                            "faustian::c": {"onlyChats": true},
                            "builtin::faustian": {"accounts": []}}}"#,
        )]);
        let read = |p: &Path| data.get(p).cloned();
        let list = all(&Places { home: None, root }, &[], &read, &no_env);
        let caps = Caps {
            http: true,
            sse: false,
        };
        let x = pick(
            &list,
            &account("claude-x", "claude"),
            root,
            caps,
            &[],
            &[],
            &Chosen::default(),
        );
        assert_eq!(
            x.names(),
            ["b"],
            "a is off; the builtin goes to no account; c goes to no chat by itself"
        );
        // A chat's own choices: c given to it, b turned off for it alone.
        let mut chosen = Chosen::default();
        assert!(chosen.set("faustian::c", true, true));
        assert!(!chosen.set("faustian::c", true, true), "already so");
        assert!(chosen.set("faustian::b", false, false));
        let only = |c: &Chosen| {
            pick(
                &list,
                &account("claude-x", "claude"),
                root,
                caps,
                &[],
                &[],
                c,
            )
            .names()
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
        };
        assert_eq!(only(&chosen), ["c"]);
        assert!(chosen.set("faustian::b", true, false), "on again");
        assert!(chosen.set("faustian::c", false, true));
        assert_eq!(only(&chosen), ["b"]);
        assert_eq!(
            chosen,
            Chosen::default(),
            "both back to their own way: nothing kept"
        );
        // Off here and then going only to the chats it is given to: given to none, this one
        // neither until given to it.
        assert!(chosen.set("faustian::b", false, false));
        assert!(chosen.set("faustian::c", true, true));
        // As the chat's panel says them: how each stands, by pick's rules.
        let rows = chat_rows(
            &list,
            &account("claude-x", "claude"),
            root,
            caps,
            &[],
            &[],
            &chosen,
            None,
        );
        let status = |name: &str| {
            let r = rows.iter().find(|r| r["name"] == name).unwrap();
            (r["status"].as_str().unwrap(), r["on"] == true)
        };
        assert_eq!(status("a"), ("off", true), "off for every chat");
        assert_eq!(status("b"), ("chat", false), "off for this chat");
        assert_eq!(status("c"), ("given", true), "given to this chat");
        assert_eq!(status("faustian"), ("account", true));
        let native = chat_rows(
            &list,
            &account("claude-x", "claude"),
            root,
            caps,
            &["faustian"],
            &[],
            &chosen,
            None,
        );
        let read_itself: Vec<&Value> = native.iter().filter(|r| r["status"] == "native").collect();
        assert_eq!(
            read_itself.len(),
            3,
            "a, b and c: its tool reads them; {native:?}"
        );
        let y = pick(
            &list,
            &account("claude-y", "claude"),
            root,
            caps,
            &[],
            &[],
            &Chosen::default(),
        );
        assert!(y.names().is_empty(), "{:?}", y.names());
        // An agent that does not take HTTP gets no address.
        let none = pick(
            &list,
            &account("claude-x", "claude"),
            root,
            Caps::default(),
            &[],
            &[],
            &Chosen::default(),
        );
        assert!(none.names().is_empty());
    }

    #[test]
    fn a_project_server_goes_to_chats_in_its_folder_only_and_a_native_source_not_twice() {
        let home = Path::new("/h");
        let root = Path::new("/r");
        let bin = tempfile::tempdir().unwrap();
        std::fs::write(bin.path().join("tool"), "").unwrap();
        let data = files(&[(
            &home.join(".claude.json"),
            r#"{"mcpServers": {"all": {"command": "tool"}},
                "projects": {"/h/w": {"mcpServers": {"here": {"command": "tool"}}}}}"#,
        )]);
        let read = |p: &Path| data.get(p).cloned();
        let list = all(
            &Places {
                home: Some(home),
                root,
            },
            &[],
            &read,
            &no_env,
        );
        let dirs = [bin.path().to_path_buf()];
        let claude = account("claude-a", "claude");
        let caps = Caps::default();
        let inside = pick(
            &list,
            &claude,
            Path::new("/h/w/sub"),
            caps,
            &[],
            &dirs,
            &Chosen::default(),
        );
        assert_eq!(inside.names(), ["faustian", "all", "here"]);
        let outside = pick(
            &list,
            &claude,
            Path::new("/h/v"),
            caps,
            &[],
            &dirs,
            &Chosen::default(),
        );
        assert_eq!(outside.names(), ["faustian", "all"]);
        // "/h/wx" is not inside "/h/w".
        let next_door = pick(
            &list,
            &claude,
            Path::new("/h/wx"),
            caps,
            &[],
            &dirs,
            &Chosen::default(),
        );
        assert_eq!(next_door.names(), ["faustian", "all"]);
        // Claude Code reads its own .claude.json: those are not given again.
        let native = pick(
            &list,
            &claude,
            Path::new("/h/w"),
            caps,
            &["claude"],
            &dirs,
            &Chosen::default(),
        );
        assert_eq!(native.names(), ["faustian"]);
        // A Codex account does not get Claude's servers until they are picked for it.
        let codex = pick(
            &list,
            &account("codex-a", "codex"),
            Path::new("/h/w"),
            caps,
            &[],
            &dirs,
            &Chosen::default(),
        );
        assert_eq!(codex.names(), ["faustian"]);
    }

    #[test]
    fn a_chat_is_given_each_server_with_its_keys_in_the_protocols_shape() {
        let root = Path::new("/r");
        let bin = tempfile::tempdir().unwrap();
        let cmd = bin.path().join("srv");
        std::fs::write(&cmd, "").unwrap();
        let body = json!({"servers": [
            {"name": "c", "type": "stdio", "command": cmd.to_string_lossy(), "args": ["--x"],
             "env": {"API_KEY": "k-1"}},
            {"name": "h", "type": "http", "url": "https://h/mcp",
             "headers": {"Authorization": "Bearer b-1"}},
        ]})
        .to_string();
        let data = files(&[(&root.join("mcp.json"), &body)]);
        let read = |p: &Path| data.get(p).cloned();
        let list = all(&Places { home: None, root }, &[], &read, &no_env);
        let given = pick(
            &list,
            &account("a", "claude"),
            root,
            Caps {
                http: true,
                sse: false,
            },
            &[],
            &[],
            &Chosen::default(),
        );
        let entries: Vec<&Value> = given
            .picks
            .iter()
            .filter_map(|p| match p {
                Pick::Server { entry, .. } => Some(entry),
                Pick::Builtin => None,
            })
            .collect();
        assert_eq!(
            entries,
            [
                &json!({"name": "c", "command": cmd.to_string_lossy(), "args": ["--x"],
                    "env": [{"name": "API_KEY", "value": "k-1"}]}),
                &json!({"type": "http", "name": "h", "url": "https://h/mcp",
                    "headers": [{"name": "Authorization", "value": "Bearer b-1"}]}),
            ]
        );
        assert_eq!(given.picks[0], Pick::Builtin);
    }

    #[test]
    fn codex_keys_from_the_environment_stay_in_the_agents_entry() {
        let home = Path::new("/h");
        let data = files(&[(
            &home.join(".codex").join("config.toml"),
            "[mcp_servers.gh]\nurl = \"https://gh/mcp?k=1\"\nbearer_token_env_var = \"GH_TOKEN\"\n\
             env_http_headers = { \"X-Key\" = \"X_KEY\" }\nhttp_headers = { \"X-Plain\" = \"p\" }\n",
        )]);
        let read = |p: &Path| data.get(p).cloned();
        let env = |k: &str| match k {
            "GH_TOKEN" => Some("ght-secret-1".to_string()),
            "X_KEY" => Some("xk-secret-2".to_string()),
            _ => None,
        };
        let list = all(
            &Places {
                home: Some(home),
                root: Path::new("/r"),
            },
            &[],
            &read,
            &env,
        );
        let gh = list.iter().find(|s| s.name == "gh").unwrap();
        let e = entry(gh);
        assert_eq!(
            e["headers"],
            json!([{"name": "X-Plain", "value": "p"}, {"name": "X-Key", "value": "xk-secret-2"},
                {"name": "Authorization", "value": "Bearer ght-secret-1"}])
        );
        let accounts = [(account("codex-a", "codex"), vec![])];
        let r = row(gh, &accounts, &[], Some(home)).to_string();
        for secret in ["ght-secret-1", "xk-secret-2", "k=1"] {
            assert!(!r.contains(secret), "{secret} in {r}");
        }
        assert!(
            r.contains("\"headerKeys\":[\"X-Plain\",\"X-Key\",\"Authorization\"]"),
            "{r}"
        );
        assert!(r.contains("\"target\":\"https://gh/mcp\""), "{r}");
        assert_eq!(
            row(gh, &accounts, &[], Some(home))["file"],
            format!(
                "~{}",
                &home.join(".codex").join("config.toml").to_string_lossy()[2..]
            )
        );
    }

    #[test]
    fn what_looks_like_a_key_is_hidden_in_a_shown_command_or_address() {
        let stdio = |command: &str, args: &[&str]| {
            found(
                "s",
                "faustian",
                None,
                None,
                Kind::Stdio,
                command.into(),
                args.iter().map(|a| (*a).to_string()).collect(),
                Vec::new(),
                String::new(),
                Vec::new(),
                false,
            )
        };
        let s = stdio(
            "npx",
            &[
                "-y",
                "@x/mcp",
                "--token",
                "short",
                "sk-abc",
                "ABCDEFGHIJKLMNOPQRSTUVWXYZ012345",
                "--api-key=v1",
                "https://u:p@host/p?key=1",
            ],
        );
        assert_eq!(
            shown_target(&s),
            "npx -y @x/mcp --token •••• •••• •••• --api-key=•••• https://host/p"
        );
        assert_eq!(shown_url("https://a.b"), "https://a.b/");
        assert_eq!(
            shown_url("https://a.b/mcp/abcdefghijklmnopqrstuvwxyz/x#f"),
            "https://a.b/mcp/••••/x"
        );
        assert_eq!(shown_url("not a url"), HIDDEN);
        assert_eq!(shown_url(""), "");
    }

    #[test]
    fn only_the_server_settings_files_are_opened_never_a_sign_in_file() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let root = home.join(".faustian-preview");
        let work = home.join("w");
        // Every file a server may come from, and the sign-in files beside them.
        let write = |p: PathBuf, t: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        write(home.join(".faustian/mcp.json"), "{}");
        write(work.join(".mcp.json"), "{}");
        write(home.join(".claude.json"), "{}");
        write(home.join(".codex/config.toml"), "");
        write(home.join(".gemini/settings.json"), "{}");
        let sign_ins = [
            home.join(".claude/.credentials.json"),
            home.join(".codex/auth.json"),
            home.join(".gemini/oauth_creds.json"),
            home.join(".local/share/opencode/auth.json"),
            root.join("accounts/claude-a/.credentials.json"),
        ];
        for f in &sign_ins {
            write(f.clone(), "{\"secret\": 1}");
        }
        let opened_now = RefCell::new(Vec::new());
        let read = |p: &Path| {
            opened_now.borrow_mut().push(p.to_path_buf());
            read_file(p)
        };
        let places = Places {
            home: Some(&home),
            root: &root,
        };
        let folders = folders_up(&work, Some(&home));
        assert_eq!(folders, std::slice::from_ref(&work));
        let list = all(&places, &folders, &read, &no_env);
        assert_eq!(list.len(), 1, "only the builtin: {list:?}");
        let allowed = opened(&places, &folders);
        assert_eq!(
            allowed,
            [
                root.join("mcp.json"),
                home.join(".faustian/mcp.json"),
                work.join(".mcp.json"),
                home.join(".claude.json"),
                home.join(".codex/config.toml"),
                home.join(".gemini/settings.json"),
            ]
        );
        let seen = opened_now.borrow();
        for p in seen.iter() {
            assert!(
                allowed.contains(p),
                "{} is not a server settings file",
                p.display()
            );
        }
        for f in &sign_ins {
            assert!(!seen.contains(f), "{} was opened", f.display());
        }
        // Accounts' folders are looked at (a link's target), never opened.
        let a = account("claude-a", "claude");
        assert!(native(&a, Some(&root.join("accounts/claude-a")), Some(&home)).is_empty());
    }

    #[test]
    fn v2s_choices_are_read_while_the_root_has_none_and_never_written() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let root = home.join(".faustian-preview");
        std::fs::create_dir_all(&root).unwrap();
        let v2 = home.join(".faustian/mcp.json");
        std::fs::create_dir_all(v2.parent().unwrap()).unwrap();
        let body = r#"{"servers": [{"name": "v2srv", "type": "http", "url": "https://v/"}],
            "choices": {"faustian::v2srv": {"enabled": false}}}"#;
        std::fs::write(&v2, body).unwrap();
        let places = Places {
            home: Some(home),
            root: &root,
        };
        let list = all(&places, &[], &read_file, &no_env);
        let s = list.iter().find(|s| s.name == "v2srv").unwrap();
        assert!(!s.enabled);
        assert_eq!(s.file.as_deref(), Some(v2.as_path()));
        assert_eq!(std::fs::read_to_string(&v2).unwrap(), body);
        assert!(!root.join(FILE).exists());
        // Once the root has its own, v2's is not read.
        std::fs::write(root.join(FILE), r#"{"servers": []}"#).unwrap();
        let list = all(&places, &[], &read_file, &no_env);
        assert!(list.iter().all(|s| s.name != "v2srv"));
        // When the root is v2's own folder, its file is the one.
        let places = Places {
            home: Some(home),
            root: &home.join(".faustian"),
        };
        let list = all(&places, &[], &read_file, &no_env);
        assert!(list.iter().any(|s| s.name == "v2srv"));
    }

    #[test]
    fn a_tool_reads_its_own_settings_when_its_folder_has_the_homes_file() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let mine = tmp.path().join("acct");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::write(home.join(".claude.json"), "{}").unwrap();
        let claude = account("claude-a", "claude");
        assert!(native(&claude, Some(&mine), Some(&home)).is_empty());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(home.join(".claude.json"), mine.join(".claude.json"))
                .unwrap();
            assert_eq!(native(&claude, Some(&mine), Some(&home)), ["claude"]);
        }
        assert_eq!(
            native(&account("ag", "antigravity"), None, Some(&home)),
            ["gemini"]
        );
        let mut g = account("gemini-default", "gemini");
        g.is_default = true;
        assert_eq!(native(&g, None, Some(&home)), ["gemini"]);
    }

    #[test]
    fn a_command_is_found_by_path_in_the_folder_or_on_the_search() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let name = if cfg!(windows) { "srv.exe" } else { "srv" };
        std::fs::write(bin.join(name), "").unwrap();
        std::fs::write(tmp.path().join("local.sh"), "").unwrap();
        let with = |c: &str| {
            found(
                "s",
                "faustian",
                None,
                None,
                Kind::Stdio,
                c.into(),
                Vec::new(),
                Vec::new(),
                String::new(),
                Vec::new(),
                false,
            )
        };
        let dirs = [bin.clone()];
        assert!(command_found(&with("srv"), None, &dirs));
        assert!(!command_found(&with("nope"), None, &dirs));
        assert!(!command_found(&with(""), None, &dirs));
        let abs = bin.join(name);
        assert!(command_found(&with(&abs.to_string_lossy()), None, &[]));
        assert!(command_found(&with("./local.sh"), Some(tmp.path()), &[]));
        assert!(!command_found(&with("./local.sh"), None, &[]));
    }

    #[test]
    fn the_folders_looked_in_stop_at_the_home() {
        let got = folders_up(Path::new("/h/a/b"), Some(Path::new("/h")));
        assert_eq!(got, [PathBuf::from("/h/a/b"), PathBuf::from("/h/a")]);
        let outside = folders_up(Path::new("/x/y"), Some(Path::new("/h")));
        assert_eq!(outside, [PathBuf::from("/x/y"), PathBuf::from("/x")]);
    }

    #[test]
    fn a_write_starts_from_the_roots_file_or_v2s_and_never_over_one_it_cannot_read() {
        let home = Path::new("/h");
        let root = Path::new("/h/.faustian-preview");
        let places = Places {
            home: Some(home),
            root,
        };
        let v2 = home.join(".faustian").join(FILE);
        let files: RefCell<HashMap<PathBuf, Vec<u8>>> = RefCell::new(HashMap::new());
        let read = |p: &Path| files.borrow().get(p).cloned();
        assert_eq!(
            for_write(&places, &read),
            Ok(json!({"servers": [], "choices": {}}))
        );
        files.borrow_mut().insert(
            v2.clone(),
            br#"{"servers": [{"name": "a"}], "x": 1}"#.to_vec(),
        );
        assert_eq!(
            for_write(&places, &read),
            Ok(json!({"servers": [{"name": "a"}], "choices": {}}))
        );
        files
            .borrow_mut()
            .insert(root.join(FILE), b"[1, 2]".to_vec());
        assert_eq!(for_write(&places, &read), Err(root.join(FILE)));
    }

    #[test]
    fn a_server_is_added_in_place_of_its_name_and_folder_and_removed_with_its_choices() {
        let ask = |v: Value| v.as_object().unwrap().clone();
        let mut data = json!({"servers": [], "choices": {}});
        let one = added(&ask(json!({"name": "s", "command": "run", "args": ["-v"],
            "env": [{"name": "K", "value": "v1"}, {"name": " ", "value": "x"}],
            "url": "https://ignored.example"})))
        .unwrap();
        assert_eq!(
            one,
            json!({"name": "s", "type": "stdio", "scope": null, "command": "run", "args": ["-v"],
                "env": {"K": "v1"}, "url": "", "headers": {}})
        );
        assert_eq!(add(&mut data, one), "faustian::s");
        // A folder is absolute on the machine it runs on: Windows needs its drive.
        let folder = if cfg!(windows) { r"C:\p" } else { "/p" };
        let web = added(&ask(
            json!({"name": "s", "type": "http", "url": "https://s.example",
            "headers": [{"name": "H", "value": "v2"}], "scope": folder}),
        ))
        .unwrap();
        assert_eq!(add(&mut data, web), format!("faustian:{folder}:s"));
        let again = added(&ask(json!({"name": "s", "command": "other"}))).unwrap();
        add(&mut data, again);
        let commands: Vec<&str> = data["servers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["command"].as_str().unwrap())
            .collect();
        assert_eq!(
            commands,
            ["", "other"],
            "the same name and folder is replaced"
        );
        choose(&mut data, "faustian::s", Some(false), None, None);
        choose(
            &mut data,
            "faustian::s",
            None,
            Some(Some(vec!["a".into()])),
            None,
        );
        choose(&mut data, "faustian::s", None, None, Some(true));
        assert_eq!(
            data["choices"]["faustian::s"],
            json!({"enabled": false, "accounts": ["a"], "onlyChats": true})
        );
        choose(&mut data, "faustian::s", None, Some(None), None);
        assert_eq!(data["choices"]["faustian::s"]["accounts"], Value::Null);
        assert!(remove(&mut data, "faustian::s"));
        assert!(!remove(&mut data, "faustian::s"));
        assert_eq!(data["servers"].as_array().unwrap().len(), 1);
        assert!(data["choices"].get("faustian::s").is_none());
        for (asked, why) in [
            (json!({"name": "a/b", "command": "x"}), Unfit::Name),
            (json!({"name": "", "command": "x"}), Unfit::Name),
            (json!({"name": "a", "command": "  "}), Unfit::Command),
            (
                json!({"name": "a", "type": "sse", "url": "file:///x"}),
                Unfit::Url,
            ),
            (
                json!({"name": "a", "command": "x", "scope": "p"}),
                Unfit::Scope,
            ),
        ] {
            assert_eq!(added(&ask(asked.clone())), Err(why), "{asked}");
        }
        for (key, ok) in [
            ("faustian::s", true),
            ("mcpjson:/p:s", true),
            ("builtin::faustian", true),
            ("other::s", false),
            ("claude::", false),
            ("s", false),
        ] {
            assert_eq!(is_key(key), ok, "{key}");
        }
    }

    #[test]
    fn an_edit_sets_what_is_given_keeps_the_rest_and_takes_away_what_is_named() {
        let mut data = json!({"servers": [], "choices": {}});
        let server = added(
            json!({"name": "db", "command": "db-mcp", "args": ["--port", "1"],
                "env": [{"name": "TOKEN", "value": "secret-1"}, {"name": "MODE", "value": "fast"}]})
            .as_object()
            .unwrap(),
        )
        .unwrap();
        let key = add(&mut data, server);
        let ask = |v: Value| v.as_object().unwrap().clone();
        // A variable named without its old value set again, one named set, one taken away.
        let now = edited(
            &data,
            &key,
            &ask(
                json!({"args": ["--port", "2"], "env": [{"name": "MODE", "value": "slow"}],
                "unsetEnv": ["GONE"]}),
            ),
        )
        .unwrap();
        assert_eq!(now["args"], json!(["--port", "2"]));
        assert_eq!(now["env"], json!({"MODE": "slow", "TOKEN": "secret-1"}));
        assert_eq!(now["name"], "db");
        assert_eq!(now["command"], "db-mcp");
        let now = edited(&data, &key, &ask(json!({"unsetEnv": ["TOKEN"]}))).unwrap();
        assert_eq!(now["env"], json!({"MODE": "fast"}));
        // In place: one server, the same key.
        assert_eq!(add(&mut data, now), key);
        assert_eq!(data["servers"].as_array().unwrap().len(), 1);
        assert_eq!(
            edited(&data, &key, &ask(json!({}))),
            Err(Unchanged::Nothing)
        );
        assert_eq!(
            edited(&data, "faustian::other", &ask(json!({"command": "x"}))),
            Err(Unchanged::NotThere)
        );
        assert_eq!(
            edited(&data, &key, &ask(json!({"command": " "}))),
            Err(Unchanged::Unfit(Unfit::Command))
        );
        // An address keeps its kind and its headers the same way.
        let web = added(
            json!({"name": "web", "type": "sse", "url": "https://a.example/mcp",
                "headers": [{"name": "Authorization", "value": "Bearer secret-2"}]})
            .as_object()
            .unwrap(),
        )
        .unwrap();
        let web_key = add(&mut data, web);
        let now = edited(
            &data,
            &web_key,
            &ask(json!({"url": "https://b.example/mcp"})),
        )
        .unwrap();
        assert_eq!(now["type"], "sse");
        assert_eq!(now["url"], "https://b.example/mcp");
        assert_eq!(now["headers"], json!({"Authorization": "Bearer secret-2"}));
    }

    #[test]
    fn what_a_card_shows_of_a_server_has_its_names_and_never_a_value() {
        let server = added(
            json!({"name": "db", "command": "db-mcp", "args": ["--api-key", "secret-3"],
                "env": [{"name": "TOKEN", "value": "secret-1"}]})
            .as_object()
            .unwrap(),
        )
        .unwrap();
        let shown = shown(&server, None);
        let text = shown.to_string();
        assert!(!text.contains("secret"), "{text}");
        assert_eq!(shown["name"], "db");
        assert_eq!(shown["type"], "stdio");
        assert_eq!(shown["envKeys"], json!(["TOKEN"]));
        assert_eq!(shown["target"], format!("db-mcp --api-key {HIDDEN}"));
    }
}
