//! The hub sees an account signed in or out (Claude Code's `/login` or `/logout` in a terminal,
//! with the account's folder) as it happens: it watches its own data root's `accounts` folder
//! for file events (no polling), and when an account's signed-in state changes it says so to
//! events subscribers (`accounts.changed {accounts}`, the `accounts.list` rows) and starts once
//! more each chat that did not start because that account was not signed in
//! ([`crate::hub::Hub::accounts_seen`]).
//!
//! Only `.claude.json` (what `/login` writes, also as its temporary file) and account folders
//! made or removed count: Claude Code writes much else in an account's folder while it works.

use notify::{Event, RecursiveMode, Watcher};
use std::path::Path;
use tokio::sync::mpsc;

/// Whether `event` may change whether an account is signed in.
pub fn counts(accounts: &Path, event: &Event) -> bool {
    event.paths.iter().any(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let parent = p.parent().and_then(Path::file_name);
        name.starts_with(".claude.json")
            || parent == accounts.file_name() && parent.is_some()
            || p.as_path() == accounts
    })
}

/// Watches `<root>/accounts` (made when missing); each event that [`counts`] is a message on
/// `tx`. The watch lasts as long as what this returns; none when the system gives no watch.
pub fn watch(root: &Path, tx: mpsc::UnboundedSender<()>) -> Option<notify::RecommendedWatcher> {
    let accounts = root.join("accounts");
    faustian_hub_life::paths::ensure_private_dir(&accounts).ok()?;
    let seen = accounts.clone();
    let mut w = notify::recommended_watcher(move |e: notify::Result<Event>| {
        if let Ok(e) = e
            && counts(&seen, &e)
        {
            let _ = tx.send(());
        }
    })
    .ok()?;
    w.watch(&accounts, RecursiveMode::Recursive).ok()?;
    Some(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::EventKind;
    use std::path::PathBuf;

    #[test]
    fn only_a_sign_in_file_or_an_account_folder_counts() {
        let accounts = PathBuf::from("/r/accounts");
        let at = |p: &str| Event::new(EventKind::Any).add_path(PathBuf::from(p));
        for yes in [
            "/r/accounts/claude/.claude.json",
            "/r/accounts/claude/.claude.json.tmp.123.456",
            "/r/accounts/work",
            "/r/accounts",
        ] {
            assert!(counts(&accounts, &at(yes)), "{yes}");
        }
        for no in [
            "/r/accounts/claude/projects/x/1.jsonl",
            "/r/accounts/claude/settings.json",
            "/r/chats/1.json",
        ] {
            assert!(!counts(&accounts, &at(no)), "{no}");
        }
    }
}
