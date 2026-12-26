//! The hub sees an account signed in or out (Claude Code's `/login` or `/logout` in a terminal,
//! with the account's folder) as it happens: it watches its own data root's `accounts` folder
//! for file events (no polling), and when an account's signed-in state changes it says so to
//! events subscribers (`accounts.changed {accounts}`, the `accounts.list` rows) and starts once
//! more each chat that did not start because that account was not signed in
//! ([`crate::hub::Hub::accounts_seen`]).
//!
//! Only `.claude.json` (what `/login` writes, also as its temporary file) and account folders
//! made or removed count: Claude Code writes much else in an account's folder while it works.
//! So the watch goes one level deep and no further: `accounts` itself and each account folder
//! in it, each without its subfolders ([`Watch::follow`]), a handful of inotify watches on
//! Linux however many projects an account has. When the system gives no watch, or stops giving
//! one, the hub says so once in its log and reads the accounts when asked, as before.

use notify::{Event, RecursiveMode, Watcher};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

/// What the watch sends.
#[derive(Debug)]
pub enum Seen {
    /// Something that may change whether an account is signed in ([`counts`]).
    Changed,
    /// The system could not watch (on Linux, the inotify limit reached).
    Failed(String),
}

/// Whether `event` may change whether an account is signed in; also an event that says some
/// were lost and the folder must be looked at again.
pub fn counts(accounts: &Path, event: &Event) -> bool {
    event.need_rescan()
        || event.paths.iter().any(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let parent = p.parent().and_then(Path::file_name);
            name.starts_with(".claude.json")
                || parent == accounts.file_name() && parent.is_some()
                || p.as_path() == accounts
        })
}

/// The watch of `<root>/accounts`; it lasts as long as this does.
pub struct Watch {
    watcher: notify::RecommendedWatcher,
    accounts: PathBuf,
    watched: BTreeSet<PathBuf>,
}

/// Watches `<root>/accounts` (made when missing), without its account folders yet
/// ([`Watch::follow`]); what it sees goes on `tx`. Why not, when the system gives no watch.
pub fn watch(root: &Path, tx: mpsc::UnboundedSender<Seen>) -> Result<Watch, String> {
    let accounts = root.join("accounts");
    faustian_hub_life::paths::ensure_private_dir(&accounts).map_err(|e| e.to_string())?;
    let seen = accounts.clone();
    let mut watcher = notify::recommended_watcher(move |e: notify::Result<Event>| {
        let _ = match e {
            Ok(e) if counts(&seen, &e) => tx.send(Seen::Changed),
            Ok(_) => Ok(()),
            Err(e) => tx.send(Seen::Failed(e.to_string())),
        };
    })
    .map_err(|e| e.to_string())?;
    watcher
        .watch(&accounts, RecursiveMode::NonRecursive)
        .map_err(|e| e.to_string())?;
    Ok(Watch {
        watcher,
        accounts,
        watched: BTreeSet::new(),
    })
}

impl Watch {
    /// Watches each account folder now in `accounts` that is not watched yet, without its
    /// subfolders, and forgets those gone. The first one the system would not watch, which is
    /// tried again the next time.
    pub fn follow(&mut self) -> Option<String> {
        let now: BTreeSet<PathBuf> = std::fs::read_dir(&self.accounts)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        for gone in self.watched.difference(&now) {
            let _ = self.watcher.unwatch(gone);
        }
        self.watched.retain(|p| now.contains(p));
        let mut failed = None;
        for dir in now.difference(&self.watched.clone()) {
            match self.watcher.watch(dir, RecursiveMode::NonRecursive) {
                Ok(()) => {
                    self.watched.insert(dir.clone());
                }
                Err(e) => {
                    let id = dir.file_name().unwrap_or_default().to_string_lossy();
                    failed.get_or_insert(format!("{id}: {e}"));
                }
            }
        }
        failed
    }

    /// The account folders watched.
    pub fn watched(&self) -> &BTreeSet<PathBuf> {
        &self.watched
    }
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
        // Events were lost: looked at again.
        let lost = Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan);
        assert!(counts(&accounts, &lost));
        for no in [
            "/r/accounts/claude/projects/x/1.jsonl",
            "/r/accounts/claude/settings.json",
            "/r/chats/1.json",
        ] {
            assert!(!counts(&accounts, &at(no)), "{no}");
        }
    }

    /// One level deep: each account folder, made before the watch or after it, is watched
    /// without its subfolders and forgotten when gone; its `.claude.json` is seen.
    #[tokio::test]
    async fn the_watch_follows_each_account_folder_and_no_deeper() {
        let root = tempfile::tempdir().unwrap();
        let accounts = root.path().join("accounts");
        std::fs::create_dir_all(accounts.join("a").join("projects").join("x")).unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut w = watch(root.path(), tx).unwrap();
        assert_eq!(w.follow(), None);
        assert_eq!(w.watched(), &BTreeSet::from([accounts.join("a")]));
        std::fs::create_dir(accounts.join("b")).unwrap();
        assert_eq!(w.follow(), None);
        assert_eq!(
            w.watched(),
            &BTreeSet::from([accounts.join("a"), accounts.join("b")])
        );
        while rx.try_recv().is_ok() {}
        std::fs::write(accounts.join("b").join(".claude.json"), "{}").unwrap();
        let seen = tokio::time::timeout(std::time::Duration::from_secs(10), rx.recv()).await;
        assert!(matches!(seen, Ok(Some(Seen::Changed))), "{seen:?}");
        std::fs::remove_dir_all(accounts.join("b")).unwrap();
        assert_eq!(w.follow(), None);
        assert_eq!(w.watched(), &BTreeSet::from([accounts.join("a")]));
    }

    /// No watch to be had (here `accounts` is a file): why, and no panic.
    #[test]
    fn a_watch_the_system_will_not_give_says_why() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("accounts"), "").unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        let e = watch(root.path(), tx).err().expect("no watch");
        assert!(!e.is_empty());
    }
}
