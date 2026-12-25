//! How an agent process is started (v2's `core/agents.js`, Claude only for now).
//!
//! Claude Code runs through the npm adapter `claude-agent-acp` on the user's `node`, the way v2
//! does it. The account is a Claude Code config folder **in the data root**:
//! `<root>/accounts/<id>` (`CLAUDE_CONFIG_DIR`), signed in once with
//! `CLAUDE_CONFIG_DIR=<that folder> claude` and `/login`. Nothing is written outside the data
//! root; the agent's environment is built from a short allow-list, not inherited.
//!
//! The adapter is looked for in `FAUSTIAN_ACP_ADAPTERS`, then `<root>/adapters`, then v2's
//! install (`~/.faustian/adapters`, read only). `FAUSTIAN_TEST_ACP` replaces the whole command
//! with a stand-in agent program (tests).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use tokio::process::Command;

/// The stand-in agent program (tests).
pub const TEST_ACP_ENV: &str = "FAUSTIAN_TEST_ACP";
/// A folder holding `node_modules/@agentclientprotocol/claude-agent-acp`.
pub const ADAPTERS_ENV: &str = "FAUSTIAN_ACP_ADAPTERS";

const ADAPTER_ENTRY: &str = "node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js";
/// The adapter version faustiand is built and tried against (Apache-2.0). It is installed by the
/// user with npm, never copied into the repository.
pub const ADAPTER_VERSION: &str = "0.116.0";

/// The installed adapter's version (its `package.json`).
fn adapter_version(entry: &Path) -> Option<String> {
    let pkg = entry.parent()?.parent()?.join("package.json");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(pkg).ok()?).ok()?;
    v["version"].as_str().map(str::to_string)
}

/// A note when the installed adapter is not the pinned version (it still runs).
pub fn version_note(found: Option<&str>) -> Option<String> {
    match found {
        Some(v) if v == ADAPTER_VERSION => None,
        Some(v) => Some(format!(
            "claude-agent-acp {v} is installed; faustiand is tried with {ADAPTER_VERSION}"
        )),
        None => Some(format!(
            "claude-agent-acp: version unknown; faustiand is tried with {ADAPTER_VERSION}"
        )),
    }
}

/// Environment variables the agent keeps from the hub's own.
const KEEP_ENV: &[&str] = &[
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

/// An account id: a folder name under `<root>/accounts`.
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

/// The Claude Code config folder of `account` in `root`.
pub fn account_dir(root: &Path, account: &str) -> PathBuf {
    root.join("accounts").join(account)
}

/// `accounts.list`: the Claude Code config folders under `<root>/accounts`, sorted. An account
/// is signed in when its own `.claude.json` has an `oauthAccount` (what `/login` writes); only
/// that key's presence is read, nothing of it is sent.
pub fn list_accounts(root: &Path) -> Vec<serde_json::Value> {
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
            let signed_in = std::fs::read(account_dir(root, &id).join(".claude.json"))
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .is_some_and(|v| v.get("oauthAccount").is_some_and(|a| !a.is_null()));
            serde_json::json!({"id": id, "label": id, "tool": "claude", "toolName": "Claude Code", "signedIn": signed_in})
        })
        .collect()
}

/// A program on `PATH`.
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        vec![".exe".into(), ".cmd".into(), String::new()]
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
        for e in &exts {
            let p = dir.join(format!("{name}{e}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn adapter_entry(root: &Path) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os(ADAPTERS_ENV) {
        dirs.push(d.into());
    }
    dirs.push(root.join("adapters"));
    if let Some(home) = faustian_link::discover::home_from_env() {
        dirs.push(home.join(".faustian").join("adapters"));
    }
    dirs.into_iter()
        .map(|d| d.join(ADAPTER_ENTRY))
        .find(|p| p.is_file())
}

fn base(program: &Path, account_dir: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.env_clear();
    for k in KEEP_ENV {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    cmd.env("CLAUDE_CONFIG_DIR", account_dir);
    if let Some(home) = faustian_link::discover::home_from_env() {
        cmd.current_dir(home);
    }
    cmd
}

/// The command that runs a Claude Code agent over ACP with `account` of `root`, and a note to
/// show (the adapter is not the pinned version). Makes the account folder (0700) when missing.
pub fn claude_command(root: &Path, account: &str) -> Result<(Command, Option<String>), String> {
    check_account(account)?;
    let dir = account_dir(root, account);
    faustian_hub_life::paths::ensure_private_dir(&dir)
        .map_err(|e| format!("account folder {}: {e}", dir.display()))?;
    if let Some(stub) = std::env::var_os(TEST_ACP_ENV).filter(|v| !v.is_empty()) {
        return Ok((base(Path::new(&stub), &dir), None));
    }
    let node = which("node").ok_or("node is not installed (the Claude adapter runs on it)")?;
    let entry = adapter_entry(root).ok_or(format!(
        "the Claude ACP adapter is not installed. Install it with: npm install --prefix {} @agentclientprotocol/claude-agent-acp@{ADAPTER_VERSION}",
        root.join("adapters").display()
    ))?;
    let note = version_note(adapter_version(&entry).as_deref());
    let mut cmd = base(&node, &dir);
    cmd.arg(OsString::from(entry));
    // The adapter uses the Claude Code installed here instead of its bundled copy (v2 does too).
    if let Some(claude) = which("claude") {
        cmd.env("CLAUDE_CODE_EXECUTABLE", claude);
    }
    Ok((cmd, note))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_are_the_folders_and_say_whether_they_are_signed_in() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(list_accounts(root).is_empty());
        std::fs::create_dir_all(root.join("accounts/work")).unwrap();
        std::fs::create_dir_all(root.join("accounts/claude")).unwrap();
        std::fs::create_dir_all(root.join("accounts/bad name")).unwrap();
        std::fs::write(root.join("accounts/stray.txt"), "x").unwrap();
        std::fs::write(
            root.join("accounts/claude/.claude.json"),
            r#"{"oauthAccount": {"accountUuid": "0"}}"#,
        )
        .unwrap();
        let a = list_accounts(root);
        let ids: Vec<&str> = a.iter().map(|v| v["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["claude", "work"]);
        assert_eq!(a[0]["signedIn"], true);
        assert_eq!(a[1]["signedIn"], false);
        assert!(
            a[0].get("oauthAccount").is_none(),
            "nothing of the login is sent"
        );
    }

    #[test]
    fn only_another_adapter_version_gets_a_note() {
        assert_eq!(version_note(Some(ADAPTER_VERSION)), None);
        assert!(
            version_note(Some("0.1.0"))
                .unwrap()
                .contains(ADAPTER_VERSION)
        );
        assert!(version_note(None).is_some());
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
