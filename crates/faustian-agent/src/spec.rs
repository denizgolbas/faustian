//! What to run: the program, its arguments and environment ([`AgentSpec`]), and the recipe for
//! Claude Code through its ACP adapter ([`claude_spec`]). The Rust form of v2's
//! `core/agents.js` (Claude only for now); moved here from `faustiand/src/agent.rs` (#185).
//!
//! The account is a Claude Code config folder **in the data root**: `<root>/accounts/<id>`
//! (`CLAUDE_CONFIG_DIR`), signed in once with `CLAUDE_CONFIG_DIR=<that folder> claude` and
//! `/login`. The agent's environment is built from a short allow-list ([`KEEP_ENV`]), never
//! inherited whole: started from inside an agent session, `CLAUDECODE`, `CLAUDE_CODE_*` or an API
//! key would otherwise reach it.

use crate::agent::AgentError;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The npm package of Claude Code's ACP adapter (Apache-2.0). Installed by the user with npm,
/// never copied into the repository.
pub const ADAPTER_PACKAGE: &str = "@agentclientprotocol/claude-agent-acp";
/// The adapter version this crate is built and tried against (plan/13: pinned).
pub const ADAPTER_VERSION: &str = "0.116.0";
/// A stand-in agent program that replaces the whole command (tests).
pub const TEST_ACP_ENV: &str = "FAUSTIAN_TEST_ACP";
/// A folder holding `node_modules/@agentclientprotocol/claude-agent-acp`, looked at first.
pub const ADAPTERS_ENV: &str = "FAUSTIAN_ACP_ADAPTERS";
/// Folders (separated as in `PATH`) that replace the whole search for `node` and `claude`:
/// `PATH`, the home's folders and the usual install folders are then not looked at (tests: a
/// machine without them, whatever this one has).
pub const TEST_PROGRAM_DIRS_ENV: &str = "FAUSTIAN_TEST_PROGRAM_DIRS";

/// Environment variables the agent keeps from its parent's; everything else is dropped.
pub const KEEP_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TMPDIR",
    "SHELL",
    "TERM",
    // Windows
    "SystemRoot",
    "SYSTEMROOT",
    "windir",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "TEMP",
    "TMP",
    "PATHEXT",
    "COMSPEC",
    "HOMEDRIVE",
    "HOMEPATH",
    "ProgramFiles",
    "ProgramData",
];

/// How to start an agent process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSpec {
    pub executable: PathBuf,
    pub args: Vec<String>,
    /// The parent's variables passed on (by name); the rest is cleared.
    pub keep_env: Vec<String>,
    /// Set on top.
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
    /// Things worth showing once (`claude` was not found); the agent runs anyway.
    pub notes: Vec<String>,
    /// The installed adapter is not the version this crate is tried with ([`version_note`]);
    /// shown once with its own code, the agent runs anyway.
    pub version: Option<VersionNote>,
    /// The adapter was taken from v2's install (`~/.faustian/adapters`, read only): shown once
    /// with its own code, the agent runs anyway; `None` otherwise.
    pub adapter_fallback: Option<AdapterFallback>,
    /// Linux: the `cgroup.procs` of the cgroup the agent's process goes into before it runs
    /// anything (o29j8t: the hub knows its processes by it). The start fails when it cannot.
    pub cgroup: Option<PathBuf>,
    /// Windows: the job the agent's process is put in before it runs anything (o29j8t:
    /// everything it starts is in it). Where the system will not, it runs without
    /// ([`crate::Agent::in_job`]).
    #[cfg(windows)]
    pub job: Option<std::sync::Arc<crate::Job>>,
}

/// The adapter taken from v2's install, read only ([`AgentSpec::adapter_fallback`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterFallback {
    /// v2's adapters folder.
    pub dir: PathBuf,
    /// The adapter's entry point in it (for a log line).
    pub entry: PathBuf,
    /// The command that installs one for v3 ([`install_hint`]).
    pub install: String,
}

impl AdapterFallback {
    /// In words, as a line of the agent's start.
    pub fn text(&self) -> String {
        format!(
            "using v2's adapter install at {} (read only); install one for v3 with: {}",
            self.dir.display(),
            self.install
        )
    }
}

impl AgentSpec {
    /// A program with the default allow-list.
    pub fn new(executable: impl Into<PathBuf>, cwd: impl Into<PathBuf>) -> Self {
        Self {
            executable: executable.into(),
            args: Vec::new(),
            keep_env: KEEP_ENV.iter().map(|s| s.to_string()).collect(),
            env: Vec::new(),
            cwd: cwd.into(),
            notes: Vec::new(),
            version: None,
            adapter_fallback: None,
            cgroup: None,
            #[cfg(windows)]
            job: None,
        }
    }
}

/// Inputs of [`claude_spec`].
#[derive(Debug, Clone, Default)]
pub struct ClaudeOpts {
    /// Faustian's data root (`~/.faustian-preview` for v3 previews).
    pub data_root: PathBuf,
    /// The account's Claude Code folder (`CLAUDE_CONFIG_DIR`), normally
    /// [`account_dir`]`(root, id)`; the caller makes it (0700). `None`: Claude Code's own sign-in,
    /// which writes to `~/.claude`, outside the data root; the hub always passes one.
    pub account_dir: Option<PathBuf>,
    /// The folder the agent works in.
    pub cwd: PathBuf,
    /// `node` to run the adapter with; `None`: looked for on the search path.
    pub node: Option<PathBuf>,
    /// The installed `claude` the adapter drives; `None`: looked for. Without one the adapter
    /// uses its bundled copy.
    pub claude: Option<PathBuf>,
}

/// The entry point of the adapter installed in an adapters folder (an npm `--prefix`).
pub fn adapter_entry(adapters_dir: &Path) -> PathBuf {
    adapters_dir
        .join("node_modules")
        .join("@agentclientprotocol")
        .join("claude-agent-acp")
        .join("dist")
        .join("index.js")
}

/// The command that installs the adapter into a data root.
pub fn install_hint(data_root: &Path) -> String {
    format!(
        "npm install --prefix '{}' {ADAPTER_PACKAGE}@{ADAPTER_VERSION}",
        data_root.join("adapters").display()
    )
}

/// An account id: a plain folder name under `<root>/accounts`.
pub fn check_account(id: &str) -> Result<(), String> {
    let ok = !id.is_empty()
        && id.len() <= 100
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if ok {
        Ok(())
    } else {
        Err(format!(
            "account {id:?}: use letters, digits, '.', '_' or '-'"
        ))
    }
}

/// The Claude Code config folder of account `id` in `root`: `<root>/accounts/<id>`, or, when
/// that is a link (to v2's folder of the account, say), the folder the link names. Claude Code
/// keeps a folder's sign-in in the keychain under the folder's path as it is given, so it gets
/// the path the account was signed in with, not the link's.
pub fn account_dir(root: &Path, id: &str) -> PathBuf {
    let accounts = root.join("accounts");
    let dir = accounts.join(id);
    match std::fs::read_link(&dir) {
        Ok(to) => accounts.join(to),
        Err(_) => dir,
    }
}

/// The Claude Code config folders under `<root>/accounts`, sorted, as `accounts.list` items
/// (`{id, label, tool, toolName, signedIn, signIn?, plan?}`). Signed in: its own `.claude.json`
/// has an `oauthAccount` (what `/login` writes); of it only `planDisplayName` is returned, as
/// `plan` (at most 30 characters; v2's usage.js reads the same). One not signed in says how:
/// `signIn: {command, then?}`, the command to paste in a terminal ([`sign_in_command`]) and what
/// to type in it after (`/login`; none in a fresh folder, [`sign_in_then`]). Every folder is
/// Claude Code's; [`list_accounts_of`] says another tool's.
pub fn list_accounts(root: &Path) -> Vec<serde_json::Value> {
    list_accounts_of(root, &|_| &crate::tools::CLAUDE)
}

/// [`list_accounts`] with each folder's tool as `tool_of` says it: `tool` and `toolName` are
/// its, and so are `signedIn` and the sign-in command ([`crate::Tool`]). A tool whose folder
/// does not say whether it is signed in has no `signedIn`, and its sign-in command all the same.
pub fn list_accounts_of(
    root: &Path,
    tool_of: &dyn Fn(&str) -> &'static crate::Tool,
) -> Vec<serde_json::Value> {
    let mut ids: Vec<String> = std::fs::read_dir(root.join("accounts"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|id| check_account(id).is_ok())
        .collect();
    ids.sort();
    ids.into_iter()
        .map(|id| {
            let dir = account_dir(root, &id);
            let tool = tool_of(&id);
            let claude = tool.seen == crate::tools::Seen::Claude;
            let signed_in = tool.signed_in(&dir);
            let mut row =
                serde_json::json!({"id": id, "label": id, "tool": tool.id, "toolName": tool.name});
            if let Some(yes) = signed_in {
                row["signedIn"] = serde_json::json!(yes);
            }
            if signed_in != Some(true) {
                let mut how = serde_json::json!({"command": tool.sign_in_command(&dir)});
                if let Some(then) = sign_in_then(&dir).filter(|_| claude) {
                    how["then"] = serde_json::json!(then);
                }
                row["signIn"] = how;
            }
            if let Some(plan) = plan(&dir).filter(|_| claude) {
                row["plan"] = serde_json::json!(plan);
            }
            row
        })
        .collect()
}

/// Whether Claude Code has been signed in with the account folder `dir` (`CLAUDE_CONFIG_DIR`):
/// its `.claude.json` names an `oauthAccount`.
pub fn signed_in(dir: &Path) -> bool {
    std::fs::read(dir.join(".claude.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|v| v.get("oauthAccount").is_some_and(|a| !a.is_null()))
}

/// The plan the account is signed in with (`oauthAccount.planDisplayName` in its `.claude.json`,
/// such as "Claude Max"), at most 30 characters; none when it does not say.
fn plan(dir: &Path) -> Option<String> {
    let b = std::fs::read(dir.join(".claude.json")).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&b).ok()?;
    let p = v["oauthAccount"]["planDisplayName"].as_str()?.trim();
    (!p.is_empty()).then(|| p.chars().take(30).collect())
}

/// What to type in Claude Code, once it is open with the account folder `dir`, to sign in:
/// `/login` when it has been run with that folder before, none when the folder is fresh (its
/// `.claude.json` is not there, or says neither `hasCompletedOnboarding` nor an
/// `oauthAccount`): Claude Code then opens on its sign-in by itself.
pub fn sign_in_then(dir: &Path) -> Option<&'static str> {
    used(dir).then_some("/login")
}

/// Whether Claude Code has been run with the account folder `dir`: its `.claude.json` says
/// `hasCompletedOnboarding` or an `oauthAccount`. A fresh folder (none of it) cannot be signed
/// in any way; a used one may be with what the folder does not show (an API key in the
/// keychain, say), so only its agent can say ([`signed_in`] reads the folder alone).
pub fn used(dir: &Path) -> bool {
    std::fs::read(dir.join(".claude.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|v| {
            v["hasCompletedOnboarding"] == true
                || v.get("oauthAccount").is_some_and(|a| !a.is_null())
        })
}

/// How to sign in once with the account folder `dir`: the command for a terminal, then
/// "then type /login" where it is needed ([`sign_in_then`]).
pub fn sign_in_hint(dir: &Path) -> String {
    let c = sign_in_command(dir);
    let shell = if cfg!(windows) { "   (PowerShell)" } else { "" };
    match sign_in_then(dir) {
        Some(then) if cfg!(windows) => format!("{c}{shell}, then type {then}"),
        Some(then) => format!("{c}   then type {then}"),
        None => format!("{c}{shell}"),
    }
}

/// The command that starts Claude Code with the account folder `dir`, to paste as it is in a
/// terminal (PowerShell on Windows); `/login` is typed in it after where it is needed
/// ([`sign_in_then`]). The folder is quoted.
pub fn sign_in_command(dir: &Path) -> String {
    let d = dir.display().to_string();
    if cfg!(windows) {
        format!("$env:CLAUDE_CONFIG_DIR='{}'; claude", d.replace('\'', "''"))
    } else {
        format!("CLAUDE_CONFIG_DIR='{}' claude", d.replace('\'', r"'\''"))
    }
}

/// The installed adapter is not [`ADAPTER_VERSION`]: the version it is, `None` when its
/// `package.json` does not say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionNote {
    pub found: Option<String>,
}

impl VersionNote {
    /// In words, as a line of the agent's start.
    pub fn text(&self) -> String {
        match &self.found {
            Some(v) => format!(
                "Claude Code's ACP adapter {v} is installed; Faustian is tried with {ADAPTER_VERSION}."
            ),
            None => format!(
                "The installed Claude Code ACP adapter does not say its version; Faustian is \
                 tried with {ADAPTER_VERSION}."
            ),
        }
    }
}

/// A note when the installed adapter is not the pinned version.
pub fn version_note(found: Option<&str>) -> Option<VersionNote> {
    match found {
        Some(v) if v == ADAPTER_VERSION => None,
        found => Some(VersionNote {
            found: found.map(str::to_string),
        }),
    }
}

/// The installed adapter's version (its `package.json`).
fn adapter_version(entry: &Path) -> Option<String> {
    let pkg = entry.parent()?.parent()?.join("package.json");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(pkg).ok()?).ok()?;
    v["version"].as_str().map(str::to_string)
}

/// Claude Code in ACP mode: `node <adapter>`, pointed at the installed `claude`
/// (`CLAUDE_CODE_EXECUTABLE`) and at the account's folder (`CLAUDE_CONFIG_DIR`).
///
/// The adapter is looked for in `FAUSTIAN_ACP_ADAPTERS`, then `<root>/adapters`, then v2's
/// install `~/.faustian/adapters` (read only; a note says so). `FAUSTIAN_TEST_ACP` replaces the
/// whole command with a stand-in agent program.
pub fn claude_spec(o: &ClaudeOpts) -> Result<AgentSpec, AgentError> {
    claude_spec_in(o, &|k| std::env::var_os(k))
}

/// [`claude_spec`] with the environment it reads given (tests).
#[doc(hidden)]
pub fn claude_spec_in(
    o: &ClaudeOpts,
    var: &dyn Fn(&str) -> Option<OsString>,
) -> Result<AgentSpec, AgentError> {
    let account_env = |spec: &mut AgentSpec| {
        if let Some(dir) = &o.account_dir {
            spec.env.push((
                "CLAUDE_CONFIG_DIR".into(),
                dir.to_string_lossy().into_owned(),
            ));
        }
    };
    if let Some(stub) = var(TEST_ACP_ENV).filter(|v| !v.is_empty()) {
        let mut spec = AgentSpec::new(PathBuf::from(stub), &o.cwd);
        account_env(&mut spec);
        return Ok(spec);
    }
    let home = home_in(var);
    let v2_adapters = home.as_ref().map(|h| h.join(".faustian").join("adapters"));
    let Some((dir, entry)) = find_adapter(&o.data_root, home.as_deref(), var) else {
        return Err(AgentError::Missing(format!(
            "Claude Code's ACP adapter is not installed. Install it with: {}",
            install_hint(&o.data_root)
        )));
    };
    let search = program_dirs(var, home.as_deref());
    let node = o
        .node
        .clone()
        .or_else(|| which_in("node", &search, var))
        .ok_or_else(node_missing)?;
    let claude = o
        .claude
        .clone()
        .or_else(|| which_in("claude", &search, var));

    let mut spec = AgentSpec::new(&node, &o.cwd);
    spec.args.push(entry.to_string_lossy().into_owned());
    spec.version = version_note(adapter_version(&entry).as_deref());
    if Some(&dir) == v2_adapters.as_ref() {
        spec.adapter_fallback = Some(AdapterFallback {
            dir: dir.clone(),
            entry: entry.clone(),
            install: install_hint(&o.data_root),
        });
    }
    // PATH: the folders of node and claude first (an app started from the desktop has a short
    // PATH), then the search path.
    let mut path: Vec<PathBuf> = Vec::new();
    let first = [Some(&node), claude.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|p| p.parent().map(Path::to_path_buf));
    for d in first.chain(search) {
        if !path.contains(&d) {
            path.push(d);
        }
    }
    if let Ok(p) = std::env::join_paths(&path) {
        spec.env
            .push(("PATH".into(), p.to_string_lossy().into_owned()));
    }
    // The adapter uses the Claude Code installed here instead of its bundled copy (v2 does too).
    match &claude {
        Some(c) => spec.env.push((
            "CLAUDE_CODE_EXECUTABLE".into(),
            c.to_string_lossy().into_owned(),
        )),
        None => spec
            .notes
            .push("`claude` was not found; the adapter uses its bundled Claude Code".into()),
    }
    account_env(&mut spec);
    Ok(spec)
}

/// The home folder the environment names (`USERPROFILE` on Windows), if any.
fn home_in(var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// The installed adapter, as its folder and its entry point: in `FAUSTIAN_ACP_ADAPTERS`, then
/// `<root>/adapters`, then v2's install `~/.faustian/adapters`.
fn find_adapter(
    data_root: &Path,
    home: Option<&Path>,
    var: &dyn Fn(&str) -> Option<OsString>,
) -> Option<(PathBuf, PathBuf)> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = var(ADAPTERS_ENV).filter(|v| !v.is_empty()) {
        dirs.push(d.into());
    }
    dirs.push(data_root.join("adapters"));
    dirs.extend(home.map(|h| h.join(".faustian").join("adapters")));
    dirs.into_iter()
        .map(|d| {
            let e = adapter_entry(&d);
            (d, e)
        })
        .find(|(_, e)| e.is_file())
}

/// Something an agent needs that is not installed on this computer, with how to install it:
/// `what` is `node`, `adapter` or `claude`; `command` is to paste as it is in a terminal
/// (PowerShell on Windows), `url` the page that says how where there is no one command;
/// `looked` where a program (`node`, `claude`) was looked for ([`LOOKED_IN`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    pub what: &'static str,
    pub command: Option<String>,
    pub url: Option<&'static str>,
    pub looked: Option<&'static str>,
}

impl Need {
    /// As `accounts.list`'s `setup` rows: `{what, command?, url?, looked?}`.
    pub fn to_json(&self) -> serde_json::Value {
        let mut row = serde_json::json!({"what": self.what});
        if let Some(c) = &self.command {
            row["command"] = serde_json::json!(c);
        }
        if let Some(u) = self.url {
            row["url"] = serde_json::json!(u);
        }
        if let Some(l) = self.looked {
            row["looked"] = serde_json::json!(l);
        }
        row
    }
}

/// What is missing on this computer for a Claude Code agent, in the order to install it:
/// Node.js (the adapter runs on it), the adapter ([`install_hint`]: npm comes with Node.js),
/// then the `claude` command (the sign-in command, [`sign_in_command`], runs it; without it
/// the adapter would use its bundled copy). Looked for as [`claude_spec`] does. Nothing with
/// `FAUSTIAN_TEST_ACP` (its stand-in agent needs none of them).
pub fn setup(data_root: &Path) -> Vec<Need> {
    setup_in(data_root, &|k| std::env::var_os(k))
}

/// [`setup`] with the environment it reads given (tests).
#[doc(hidden)]
pub fn setup_in(data_root: &Path, var: &dyn Fn(&str) -> Option<OsString>) -> Vec<Need> {
    if var(TEST_ACP_ENV).is_some_and(|v| !v.is_empty()) {
        return Vec::new();
    }
    let home = home_in(var);
    let search = program_dirs(var, home.as_deref());
    let mut needs = Vec::new();
    if which_in("node", &search, var).is_none() {
        needs.push(Need {
            what: "node",
            command: if cfg!(target_os = "macos") {
                Some("brew install node".into())
            } else if cfg!(windows) {
                Some("winget install OpenJS.NodeJS.LTS".into())
            } else {
                None
            },
            url: Some("https://nodejs.org"),
            looked: Some(LOOKED_IN),
        });
    }
    if find_adapter(data_root, home.as_deref(), var).is_none() {
        needs.push(Need {
            what: "adapter",
            command: Some(install_hint(data_root)),
            url: None,
            looked: None,
        });
    }
    if which_in("claude", &search, var).is_none() {
        needs.push(Need {
            what: "claude",
            command: Some(claude_install_command().into()),
            url: None,
            looked: Some(LOOKED_IN),
        });
    }
    needs
}

/// The command that installs Claude Code (its own installer), for a terminal of this system.
pub fn claude_install_command() -> &'static str {
    if cfg!(windows) {
        "irm https://claude.ai/install.ps1 | iex"
    } else {
        "curl -fsSL https://claude.ai/install.sh | bash"
    }
}

/// No `node` found: what is missing and how to get it.
fn node_missing() -> AgentError {
    AgentError::Missing(format!(
        "Node.js (`node`) was not found; Claude Code's adapter runs on it. Install Node.js \
         (https://nodejs.org, or `brew install node` on a Mac). Looked in: {LOOKED_IN}."
    ))
}

/// Where `node` and `claude` are looked for: `FAUSTIAN_TEST_PROGRAM_DIRS` alone when it is set,
/// else [`search_dirs`].
fn program_dirs(var: &dyn Fn(&str) -> Option<OsString>, home: Option<&Path>) -> Vec<PathBuf> {
    match var(TEST_PROGRAM_DIRS_ENV) {
        Some(dirs) => std::env::split_paths(&dirs)
            .filter(|d| !d.as_os_str().is_empty())
            .collect(),
        None => search_dirs(var, home),
    }
}

/// `PATH`, then the folders a user's own installs put programs in ([`home_dirs`]: an app
/// started from the desktop or Finder does not get the shell's `PATH`), then the machine's usual
/// install folders (Homebrew's two, then the system's). An empty entry (an empty `PATH` is one)
/// is left out: it would mean the working folder.
fn search_dirs(var: &dyn Fn(&str) -> Option<OsString>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = var("PATH")
        .map(|p| {
            std::env::split_paths(&p)
                .filter(|d| !d.as_os_str().is_empty())
                .collect()
        })
        .unwrap_or_default();
    let mut more = home_dirs(var, home);
    if cfg!(windows) {
        if let Some(pf) = var("ProgramFiles").filter(|v| !v.is_empty()) {
            more.push(PathBuf::from(pf).join("nodejs"));
        }
    } else {
        more.extend(
            [
                "/opt/homebrew/bin",
                "/usr/local/bin",
                "/home/linuxbrew/.linuxbrew/bin",
                "/usr/bin",
                "/bin",
            ]
            .map(PathBuf::from),
        );
    }
    for d in more {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    if cfg!(windows) {
        dirs = unique_ignoring_case(dirs);
    }
    dirs
}

/// `dirs` with a folder that is there again (its letters in another case, a separator at its
/// end) left out, the first kept: Windows' file names do not tell case apart (v2's `uniqueCi`).
fn unique_ignoring_case(dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    dirs.into_iter()
        .filter(|d| {
            let key = d.to_string_lossy().to_lowercase();
            seen.insert(key.trim_end_matches(['\\', '/']).to_string())
        })
        .collect()
}

/// The folders of the user's own installs, as [`LOOKED_IN`] says: the version folders of the
/// Node.js version managers (nvm, fnm, asdf, mise), newest version first whichever manager it
/// is of, then the managers' shims (volta, asdf, mise), then the folders `claude`'s installer
/// and npm's own prefix use, then a Homebrew in the home. Each manager's folder is the one its
/// variable names (`NVM_DIR`, `FNM_DIR`, `ASDF_DATA_DIR`, `MISE_DATA_DIR`, `VOLTA_HOME`) when
/// it is set.
fn home_dirs(var: &dyn Fn(&str) -> Option<OsString>, home: Option<&Path>) -> Vec<PathBuf> {
    let set = |k: &str| var(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let under = |k: &str, rel: &str| set(k).or_else(|| home.map(|h| h.join(rel)));
    // (versions folder, the folder in a version that holds the programs)
    let mut managed: Vec<(PathBuf, &str)> = Vec::new();
    let mut shims: Vec<PathBuf> = Vec::new();
    let mut user: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        let appdata = set("APPDATA");
        if let Some(d) = set("NVM_SYMLINK") {
            shims.push(d);
        }
        if let Some(d) = set("NVM_HOME").or_else(|| appdata.as_ref().map(|a| a.join("nvm"))) {
            managed.push((d, ""));
        }
        if let Some(d) = set("FNM_DIR").or_else(|| appdata.as_ref().map(|a| a.join("fnm"))) {
            managed.push((d.join("node-versions"), "installation"));
        }
        if let Some(d) = set("VOLTA_HOME").or_else(|| set("LOCALAPPDATA").map(|l| l.join("Volta")))
        {
            shims.push(d.join("bin"));
        }
        user.extend(appdata.map(|a| a.join("npm")));
        user.extend(home.map(|h| h.join(".local").join("bin")));
        // Where WinGet puts the programs it installs (node, claude): links to them.
        let local = set("LOCALAPPDATA").or_else(|| home.map(|h| h.join("AppData").join("Local")));
        user.extend(local.map(|l| l.join("Microsoft").join("WinGet").join("Links")));
    } else {
        let data = set("XDG_DATA_HOME").or_else(|| home.map(|h| h.join(".local/share")));
        if let Some(d) = under("NVM_DIR", ".nvm") {
            managed.push((d.join("versions/node"), "bin"));
        }
        let fnm_dirs = match set("FNM_DIR") {
            Some(d) => vec![d],
            None => {
                let mut v: Vec<PathBuf> = Vec::new();
                if cfg!(target_os = "macos") {
                    v.extend(home.map(|h| h.join("Library/Application Support/fnm")));
                }
                v.extend(data.as_ref().map(|d| d.join("fnm")));
                v.extend(home.map(|h| h.join(".fnm")));
                v
            }
        };
        for d in fnm_dirs {
            managed.push((d.join("node-versions"), "installation/bin"));
        }
        let asdf = under("ASDF_DATA_DIR", ".asdf");
        if let Some(d) = &asdf {
            managed.push((d.join("installs/nodejs"), "bin"));
        }
        let mise = set("MISE_DATA_DIR").or_else(|| data.as_ref().map(|d| d.join("mise")));
        if let Some(d) = &mise {
            managed.push((d.join("installs/node"), "bin"));
        }
        shims.extend(under("VOLTA_HOME", ".volta").map(|d| d.join("bin")));
        shims.extend(asdf.map(|d| d.join("shims")));
        shims.extend(mise.map(|d| d.join("shims")));
        if let Some(h) = home {
            user.push(h.join(".local/bin"));
            user.push(h.join(".claude/local"));
            user.push(h.join(".npm-global/bin"));
            user.push(h.join(".linuxbrew/bin"));
        }
    }
    let mut versions: Vec<(Vec<u64>, PathBuf)> = Vec::new();
    for (dir, inner) in managed {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            if let Some(v) = e.file_name().to_str().and_then(version_of) {
                let d = e.path();
                versions.push((v, if inner.is_empty() { d } else { d.join(inner) }));
            }
        }
    }
    // Newest first; the same version in two managers keeps the managers' order.
    versions.sort_by(|a, b| b.0.cmp(&a.0));
    let mut dirs: Vec<PathBuf> = versions.into_iter().map(|(_, d)| d).collect();
    for d in shims.into_iter().chain(user) {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    dirs
}

/// A version folder's name as numbers: `v22.11.0` or `22.11.0`; `None` for anything else (an
/// alias, `system`, a `.tmp` folder).
fn version_of(name: &str) -> Option<Vec<u64>> {
    let digits = name.strip_prefix('v').unwrap_or(name);
    digits.split('.').map(|n| n.parse().ok()).collect()
}

/// Where `node` and `claude` are looked for, as a notice can say it when they are not found
/// (folders under the home written with `~`; a manager's variable stands for its folder when
/// it is set).
pub const LOOKED_IN: &str = if cfg!(windows) {
    "PATH, %NVM_SYMLINK%, %APPDATA%\\nvm\\<version> (nvm-windows), \
     %APPDATA%\\fnm\\node-versions\\<version>\\installation, %LOCALAPPDATA%\\Volta\\bin, \
     %APPDATA%\\npm, ~\\.local\\bin, %LOCALAPPDATA%\\Microsoft\\WinGet\\Links, \
     %ProgramFiles%\\nodejs"
} else if cfg!(target_os = "macos") {
    "PATH, ~/.nvm/versions/node/<version>/bin, \
     ~/Library/Application Support/fnm/node-versions/<version>/installation/bin (or under \
     ~/.local/share/fnm, ~/.fnm), ~/.asdf/installs/nodejs/<version>/bin, \
     ~/.local/share/mise/installs/node/<version>/bin, ~/.volta/bin, ~/.asdf/shims, \
     ~/.local/share/mise/shims, ~/.local/bin, ~/.claude/local, ~/.npm-global/bin, \
     /opt/homebrew/bin, /usr/local/bin, /usr/bin, /bin"
} else {
    "PATH, ~/.nvm/versions/node/<version>/bin, \
     ~/.local/share/fnm/node-versions/<version>/installation/bin (or under ~/.fnm), \
     ~/.asdf/installs/nodejs/<version>/bin, ~/.local/share/mise/installs/node/<version>/bin, \
     ~/.volta/bin, ~/.asdf/shims, ~/.local/share/mise/shims, ~/.local/bin, ~/.claude/local, \
     ~/.npm-global/bin, ~/.linuxbrew/bin, /home/linuxbrew/.linuxbrew/bin, /usr/local/bin, \
     /usr/bin, /bin"
};

/// `PATH` for the programs the hub's terminals run (fpbz85): the folders `node` and `claude` are
/// looked for in ([`program_dirs`]), so a terminal finds what the user's own shell finds even when
/// the app was started from the desktop with a short `PATH`.
pub fn program_path() -> Option<OsString> {
    let home = faustian_link::discover::home_from_env();
    std::env::join_paths(program_dirs(&|k| std::env::var_os(k), home.as_deref())).ok()
}

/// A program on `PATH` or in the usual install folders. On Windows the name is tried with each
/// of [`program_exts`], never bare (npm puts a shell script without one beside its `.cmd`),
/// unless it has an extension of its own (a `.cmd` cannot yet be the adapter's `claude`: v2
/// reads the script it wraps; Ü0 is macOS first).
pub fn which(name: &str) -> Option<PathBuf> {
    let home = faustian_link::discover::home_from_env();
    let var = |k: &str| std::env::var_os(k);
    which_in(name, &program_dirs(&var, home.as_deref()), &var)
}

fn which_in(
    name: &str,
    dirs: &[PathBuf],
    var: &dyn Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let names: Vec<String> = if !cfg!(windows) || Path::new(name).extension().is_some() {
        vec![name.to_string()]
    } else {
        let pathext = var("PATHEXT").map(|v| v.to_string_lossy().into_owned());
        program_exts(pathext.as_deref())
            .into_iter()
            .map(|e| format!("{name}{e}"))
            .collect()
    };
    dirs.iter()
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .find(|p| is_program(p))
}

/// The extensions a program may have on Windows, as v2's `programExts`: `PATHEXT`'s (`.COM;
/// .EXE;.BAT;.CMD` when it is not set) that are a program's (`.exe`, `.cmd`, `.bat`, `.com`), in
/// its order, then `.exe`, `.cmd`, `.bat` and `.ps1` last, each once.
fn program_exts(pathext: Option<&str>) -> Vec<String> {
    let listed = pathext
        .filter(|v| !v.is_empty())
        .unwrap_or(".COM;.EXE;.BAT;.CMD");
    let mut exts: Vec<String> = Vec::new();
    let kept = listed
        .split(';')
        .map(str::to_lowercase)
        .filter(|e| [".exe", ".cmd", ".bat", ".com"].contains(&e.as_str()));
    for e in kept.chain([".exe", ".cmd", ".bat", ".ps1"].map(String::from)) {
        if !exts.contains(&e) {
            exts.push(e);
        }
    }
    exts
}

fn is_program(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

#[cfg(test)]
mod tests {
    /// A terminal's `PATH` has the hub's own folders and the usual install folders, as the
    /// search for `node` and `claude` does.
    #[test]
    fn a_terminal_path_has_the_folders_programs_are_looked_for_in() {
        let path = super::program_path().expect("a PATH");
        let dirs: Vec<std::path::PathBuf> = std::env::split_paths(&path).collect();
        if std::env::var_os(super::TEST_PROGRAM_DIRS_ENV).is_none() {
            for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
                if !d.as_os_str().is_empty() {
                    assert!(dirs.contains(&d), "{d:?} missing from {dirs:?}");
                }
            }
            #[cfg(unix)]
            assert!(dirs.contains(&std::path::PathBuf::from("/usr/bin")));
        }
    }

    /// v2's platform test (testing/oracle/units.json), finding programs: in an npm-style install
    /// (`tool`, a shell script, beside `tool.cmd` and `tool.ps1`), Windows finds `tool.cmd`, never
    /// the bare script; macOS and Linux find the executable itself. A folder that is not there is
    /// passed over.
    #[test]
    fn a_program_is_found_as_v2_finds_it() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("tool"), "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(bin.join("tool"), std::fs::Permissions::from_mode(0o755))
                .unwrap();
        }
        std::fs::write(bin.join("tool.cmd"), "@ECHO off\r\n").unwrap();
        std::fs::write(bin.join("tool.ps1"), "#!/usr/bin/env pwsh\r\n").unwrap();
        let dirs = [tmp.path().join("nothing"), bin.clone()];
        let want = if cfg!(windows) { "tool.cmd" } else { "tool" };
        assert_eq!(
            super::which_in("tool", &dirs, &|_| None),
            Some(bin.join(want))
        );
    }

    /// v2's platform test, the search path: `PATH` split at the system's separator, then the
    /// user's own install folders (on Windows npm's `%APPDATA%\npm`, Claude's installer's
    /// `~\.local\bin` and WinGet's `%LOCALAPPDATA%\Microsoft\WinGet\Links`; elsewhere
    /// `~/.local/bin`), none twice, on Windows whatever its case (go33ir).
    #[test]
    fn the_search_path_is_path_then_the_users_installs() {
        use std::ffi::OsString;
        use std::path::PathBuf;
        let (home, path, more): (&str, &str, Vec<&str>) = if cfg!(windows) {
            (
                r"C:\Users\Ada",
                r"C:\Windows\system32;C:\Tools",
                vec![
                    r"C:\Users\Ada\AppData\Roaming\npm",
                    r"C:\Users\Ada\.local\bin",
                    r"C:\Users\Ada\AppData\Local\Microsoft\WinGet\Links",
                ],
            )
        } else {
            ("/home/ada", "/x/bin:/y/bin", vec!["/home/ada/.local/bin"])
        };
        let var = |k: &str| -> Option<OsString> {
            match k {
                "PATH" => Some(path.into()),
                "APPDATA" if cfg!(windows) => Some(r"C:\Users\Ada\AppData\Roaming".into()),
                "LOCALAPPDATA" if cfg!(windows) => Some(r"C:\Users\Ada\AppData\Local".into()),
                _ => None,
            }
        };
        let dirs = super::search_dirs(&var, Some(std::path::Path::new(home)));
        let from_path: Vec<PathBuf> = std::env::split_paths(path).collect();
        assert_eq!(dirs[..from_path.len()], from_path[..], "PATH first, split");
        for d in more {
            assert!(dirs.contains(&PathBuf::from(d)), "{d} in {dirs:?}");
        }
        let mut seen = dirs.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), dirs.len(), "none twice: {dirs:?}");
        // On Windows a folder that is on PATH twice in another case (and with a separator at
        // its end) is there once, the first; so is one of the user's that PATH already has.
        if cfg!(windows) {
            let path = r"C:\Tools;c:\tools\;C:\USERS\ADA\APPDATA\ROAMING\NPM";
            let var = |k: &str| -> Option<OsString> {
                match k {
                    "PATH" => Some(path.into()),
                    "APPDATA" => Some(r"C:\Users\Ada\AppData\Roaming".into()),
                    _ => None,
                }
            };
            let dirs = super::search_dirs(&var, Some(std::path::Path::new(home)));
            let keys: Vec<String> = dirs
                .iter()
                .map(|d| {
                    d.to_string_lossy()
                        .to_lowercase()
                        .trim_end_matches('\\')
                        .to_string()
                })
                .collect();
            let mut once = keys.clone();
            once.sort();
            once.dedup();
            assert_eq!(
                once.len(),
                keys.len(),
                "none twice, whatever its case: {dirs:?}"
            );
            assert_eq!(
                dirs[0],
                PathBuf::from(r"C:\Tools"),
                "the first kept: {dirs:?}"
            );
        }
    }

    /// v2's platform test, the program extensions on Windows: `PATHEXT`'s that are a program's,
    /// `.exe` and `.cmd` before `.ps1`, which is last; no other (`.vbs`); `.COM;.EXE;.BAT;.CMD`
    /// when `PATHEXT` is not set (go33ir).
    #[test]
    fn a_programs_extensions_on_windows_are_pathexts_then_ps1() {
        let e = super::program_exts(Some(".COM;.EXE;.BAT;.CMD;.VBS"));
        assert_eq!(e, [".com", ".exe", ".bat", ".cmd", ".ps1"], "{e:?}");
        assert!(!e.iter().any(|x| x == ".vbs"), "{e:?}");
        assert_eq!(e.last().map(String::as_str), Some(".ps1"));
        // An order of its own is kept; the ones it leaves out come after it.
        assert_eq!(
            super::program_exts(Some(".CMD;.EXE")),
            [".cmd", ".exe", ".bat", ".ps1"]
        );
        assert_eq!(
            super::program_exts(None),
            super::program_exts(Some(".COM;.EXE;.BAT;.CMD"))
        );
        assert_eq!(super::program_exts(Some("")), super::program_exts(None));
    }

    /// A folder there again in another case, or with a separator at its end, is left out; the
    /// first is kept (v2's `uniqueCi`).
    #[test]
    fn a_folder_there_again_in_another_case_is_there_once() {
        use std::path::PathBuf;
        let dirs = [
            r"C:\Tools",
            r"c:\tools\",
            r"C:\Bin",
            r"c:\BIN\\",
            r"D:\Tools",
        ]
        .map(PathBuf::from);
        assert_eq!(
            super::unique_ignoring_case(dirs.to_vec()),
            [r"C:\Tools", r"C:\Bin", r"D:\Tools"].map(PathBuf::from)
        );
    }

    /// A program WinGet installed, in its `Links` folder under `%LOCALAPPDATA%`, is found
    /// though `PATH` does not name the folder (go33ir); so is one named with its extension, and
    /// one of `PATHEXT`'s own order.
    #[cfg(windows)]
    #[test]
    fn a_program_winget_installed_is_found() {
        use std::ffi::OsString;
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("Local");
        let links = local.join("Microsoft").join("WinGet").join("Links");
        std::fs::create_dir_all(&links).unwrap();
        std::fs::write(links.join("fakeprog.exe"), b"MZ").unwrap();
        std::fs::write(links.join("both.bat"), b"@ECHO off\r\n").unwrap();
        std::fs::write(links.join("both.cmd"), b"@ECHO off\r\n").unwrap();
        let empty = tmp.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let var = |k: &str| -> Option<OsString> {
            match k {
                "PATH" => Some(empty.clone().into_os_string()),
                "LOCALAPPDATA" => Some(local.clone().into_os_string()),
                "PATHEXT" => Some(".EXE;.BAT;.CMD".into()),
                _ => None,
            }
        };
        let dirs = super::program_dirs(&var, Some(&tmp.path().join("home")));
        assert!(dirs.contains(&links), "{dirs:?}");
        assert_eq!(
            super::which_in("fakeprog", &dirs, &var),
            Some(links.join("fakeprog.exe"))
        );
        assert_eq!(
            super::which_in("fakeprog.exe", &dirs, &var),
            Some(links.join("fakeprog.exe"))
        );
        assert_eq!(
            super::which_in("both", &dirs, &var),
            Some(links.join("both.bat")),
            "PATHEXT's order: .BAT before .CMD"
        );
        assert_eq!(super::which_in("nothing", &dirs, &var), None);
    }

    /// A plain account folder is `<root>/accounts/<id>`; a link there gives the folder it names,
    /// as written (an absolute one) or under `accounts` (a relative one), and so do the sign-in
    /// command and the agent's `CLAUDE_CONFIG_DIR`.
    #[cfg(unix)]
    #[test]
    fn an_account_folder_that_is_a_link_is_the_folder_it_names() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let elsewhere = tmp.path().join("v2/accounts/work");
        std::fs::create_dir_all(root.join("accounts/plain")).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::create_dir_all(root.join("shared")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, root.join("accounts/work")).unwrap();
        std::os::unix::fs::symlink("../shared", root.join("accounts/rel")).unwrap();
        assert_eq!(account_dir(&root, "plain"), root.join("accounts/plain"));
        assert_eq!(account_dir(&root, "work"), elsewhere);
        assert_eq!(account_dir(&root, "rel"), root.join("accounts/../shared"));
        assert_eq!(account_dir(&root, "none"), root.join("accounts/none"));
        let a = list_accounts(&root);
        let work = a.iter().find(|v| v["id"] == "work").unwrap();
        assert_eq!(work["signIn"]["command"], sign_in_command(&elsewhere));
        let o = ClaudeOpts {
            data_root: root.clone(),
            account_dir: Some(account_dir(&root, "work")),
            cwd: tmp.path().to_path_buf(),
            ..Default::default()
        };
        let spec = claude_spec_in(&o, &|k| {
            (k == TEST_ACP_ENV).then(|| std::ffi::OsString::from("/bin/true"))
        })
        .unwrap();
        assert!(
            spec.env
                .iter()
                .any(|(k, v)| k == "CLAUDE_CONFIG_DIR" && *v == elsewhere.to_string_lossy()),
            "{:?}",
            spec.env
        );
    }

    use super::*;

    #[test]
    fn a_missing_node_says_how_to_get_it() {
        let text = node_missing().to_string();
        assert!(
            text.contains("Node.js") && text.contains("https://nodejs.org"),
            "{text}"
        );
    }

    #[test]
    fn the_sign_in_hint_names_the_folder_and_login() {
        // A fresh folder: Claude Code opens on its sign-in by itself, nothing to type.
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("accounts/claude");
        std::fs::create_dir_all(&dir).unwrap();
        let h = sign_in_hint(&dir);
        assert!(h.contains("CLAUDE_CONFIG_DIR"), "{h}");
        assert!(h.contains(&dir.display().to_string()), "{h}");
        assert!(!h.contains("/login"), "{h}");
        assert_eq!(sign_in_then(&dir), None);
        assert!(!signed_in(&dir), "no sign-in");
        assert!(!used(&dir), "fresh: it cannot be signed in any way");
        // Claude Code was run with it before (signed out since): `/login` is typed in it.
        std::fs::write(
            dir.join(".claude.json"),
            r#"{"hasCompletedOnboarding": true}"#,
        )
        .unwrap();
        assert_eq!(sign_in_then(&dir), Some("/login"));
        let h = sign_in_hint(&dir);
        assert!(h.contains("then type /login"), "{h}");
        assert!(!signed_in(&dir), "run, not signed in");
        assert!(
            used(&dir),
            "run: an API key would leave nothing here, its agent says"
        );
        // Run once but left before its set-up ended: it opens on it again.
        std::fs::write(dir.join(".claude.json"), r#"{"numStartups": 1}"#).unwrap();
        assert_eq!(sign_in_then(&dir), None);
        assert!(!used(&dir));
    }

    #[test]
    fn a_sign_in_command_is_pasted_as_it_is() {
        let dir = Path::new("/tmp/it's here/accounts/work");
        let c = sign_in_command(dir);
        if cfg!(windows) {
            assert_eq!(
                c,
                "$env:CLAUDE_CONFIG_DIR='/tmp/it''s here/accounts/work'; claude"
            );
        } else {
            assert_eq!(
                c,
                r"CLAUDE_CONFIG_DIR='/tmp/it'\''s here/accounts/work' claude"
            );
        }
        assert!(
            sign_in_hint(dir).starts_with(&c),
            "the hint is the command, then /login"
        );
    }

    #[test]
    fn accounts_are_the_folders_and_say_whether_they_are_signed_in() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(list_accounts(root).is_empty());
        std::fs::create_dir_all(root.join("accounts/work")).unwrap();
        std::fs::create_dir_all(root.join("accounts/claude")).unwrap();
        std::fs::create_dir_all(root.join("accounts/old")).unwrap();
        std::fs::write(
            root.join("accounts/old/.claude.json"),
            r#"{"hasCompletedOnboarding": true}"#,
        )
        .unwrap();
        std::fs::create_dir_all(root.join("accounts/bad name")).unwrap();
        std::fs::write(root.join("accounts/stray.txt"), "x").unwrap();
        std::fs::write(
            root.join("accounts/claude/.claude.json"),
            r#"{"oauthAccount": {"accountUuid": "0"}}"#,
        )
        .unwrap();
        let a = list_accounts(root);
        let ids: Vec<&str> = a.iter().map(|v| v["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["claude", "old", "work"]);
        assert_eq!(a[0]["signedIn"], true);
        assert_eq!(a[2]["signedIn"], false);
        assert!(a[0].get("signIn").is_none(), "signed in: nothing to do");
        let work = account_dir(root, "work");
        assert_eq!(
            a[2]["signIn"],
            serde_json::json!({"command": sign_in_command(&work)}),
            "a fresh folder: Claude Code opens on its sign-in, nothing to type"
        );
        // Claude Code was run with it before: `/login` is typed in it.
        assert_eq!(a[1]["signedIn"], false);
        assert_eq!(
            a[1]["signIn"],
            serde_json::json!({"command": sign_in_command(&account_dir(root, "old")), "then": "/login"})
        );
        let c = a[2]["signIn"]["command"].as_str().unwrap();
        assert!(
            c.contains(&*work.to_string_lossy()) && c.contains("claude"),
            "{c}"
        );
        assert!(!c.contains("/login"), "the command alone, to paste");
        assert!(
            a[0].get("oauthAccount").is_none(),
            "nothing of the login is sent"
        );
    }

    #[test]
    fn a_signed_in_account_says_its_plan_and_nothing_else_of_its_login() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("accounts/max")).unwrap();
        std::fs::create_dir_all(root.join("accounts/bare")).unwrap();
        std::fs::write(
            root.join("accounts/max/.claude.json"),
            r#"{"oauthAccount": {"accountUuid": "0", "emailAddress": "someone@example.com",
                "planDisplayName": " Claude Max with a very long plan name here "}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("accounts/bare/.claude.json"),
            r#"{"oauthAccount": {"accountUuid": "1"}}"#,
        )
        .unwrap();
        let a = list_accounts(root);
        assert_eq!(a[0]["id"], "bare");
        assert!(a[0].get("plan").is_none(), "it does not say");
        assert_eq!(
            a[1]["plan"], "Claude Max with a very long pl",
            "trimmed, cut at 30"
        );
        assert!(
            !a[1].to_string().contains("example.com"),
            "nothing else of the login: {}",
            a[1]
        );
    }

    #[test]
    fn only_another_adapter_version_gets_a_note() {
        assert_eq!(version_note(Some(ADAPTER_VERSION)), None);
        let other = version_note(Some("0.1.0")).unwrap();
        assert_eq!(other.found.as_deref(), Some("0.1.0"));
        let text = other.text();
        assert!(
            text.contains("0.1.0") && text.contains(ADAPTER_VERSION),
            "{text}"
        );
        let unknown = version_note(None).unwrap();
        assert_eq!(unknown.found, None);
        assert!(unknown.text().contains(ADAPTER_VERSION));
    }

    #[test]
    fn account_ids_are_plain_folder_names() {
        for ok in ["claude", "claude-work", "a.b_c"] {
            assert!(check_account(ok).is_ok(), "{ok}");
        }
        for bad in ["", ".", "..", "a/b", "../x", "a b", "x\\y"] {
            assert!(check_account(bad).is_err(), "{bad}");
        }
    }
}
