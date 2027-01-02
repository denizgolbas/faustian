//! Whom an agent may reach through the faustian MCP server (g19yb1, plan/13 "Ajanların erişimi",
//! coordinator's decision of 27 Dec 2026), as v2 decided it: chats on the same work reach each
//! other freely; any other chat as the user's setting says.
//!
//! - **Same work** (v2's `sameWork`), the first that holds, in this order: `team` (both chats
//!   were started with the team on: what "Ekip" gave before stays), `started` (one started the
//!   other, through a chain of starts), `folder` (the same folder, or one inside the other,
//!   compared by path components; on Windows without regard to case; never the home folder or
//!   a disk's root), `project` (both work on items of one work-item project).
//! - **Free** (plan/18 `mcp.sameWorkFree`, on by default): chats on the same work reach each
//!   other without a question. Off, the same work is like any other: the setting decides.
//! - **The setting** ([`Reach`]; the user's only): `ask` (the default: the user is asked),
//!   `linked` (only the same work), `all` (every chat).
//! - **canMessage** ([`can_message`]) is `true`, `"ask"` or `false`; one's own chat is `false`
//!   (one answers in one's own reply), as in v2's list.
//!
//! Only this computer's chats: another computer's are not reached this way.

use serde_json::{Value, json};
use std::path::Path;

/// The user's setting for chats not on the same work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    /// The user is asked (v2's default).
    #[default]
    Ask,
    /// Only chats on the same work.
    Linked,
    /// Every chat, without asking.
    All,
}

impl Reach {
    /// The setting's word, as v2's `faustian.mcp.agentReach` has it.
    pub fn word(self) -> &'static str {
        match self {
            Reach::Ask => "ask",
            Reach::Linked => "linked",
            Reach::All => "all",
        }
    }

    /// The setting from its word; none for any other.
    pub fn from_word(word: &str) -> Option<Reach> {
        match word {
            "ask" => Some(Reach::Ask),
            "linked" => Some(Reach::Linked),
            "all" => Some(Reach::All),
            _ => None,
        }
    }
}

/// What the rules read of a chat.
#[derive(Clone, Copy, Debug)]
pub struct Chat<'a> {
    pub key: &'a str,
    pub folder: &'a str,
    pub team: bool,
    /// The key of the chat whose agent started it.
    pub started_by: Option<&'a str>,
    /// The folder of the work-item project whose item it works on, if it does.
    pub project: Option<&'a str>,
}

/// Why `from` and `to` are on the same work ("team", "started" or "folder"), none when they
/// are not (or are one chat). `chats` are all the chats, for chains of starts.
pub fn same_work(chats: &[Chat], from: &Chat, to: &Chat) -> Option<&'static str> {
    if from.key == to.key {
        return None;
    }
    if from.team && to.team {
        return Some("team");
    }
    if started(chats, from.key, to.key) || started(chats, to.key, from.key) {
        return Some("started");
    }
    if same_folder(from.folder, to.folder) {
        return Some("folder");
    }
    if from.project.is_some() && from.project == to.project {
        return Some("project");
    }
    None
}

/// Whether `by` started `key`, directly or through a chain of starts.
fn started(chats: &[Chat], by: &str, key: &str) -> bool {
    let mut at = key;
    // A chain is short (plan/13: depth 2); the bound only keeps a broken one from looping.
    for _ in 0..=chats.len() {
        let Some(up) = chats
            .iter()
            .find(|c| c.key == at)
            .and_then(|c| c.started_by)
        else {
            return false;
        };
        if up == by {
            return true;
        }
        at = up;
    }
    false
}

/// The same folder, or one inside the other (whole path components: `/a/b` is not inside
/// `/a/bc`); empty is no folder. The home folder and a disk's root are on no one's work (v2's
/// `sameWorkFolder`): a chat opened there would count as working on everything under it. The
/// home is the hub's, as the system has it ([`home`]).
pub fn same_folder(a: &str, b: &str) -> bool {
    same_folder_at(a, b, home())
}

/// [`same_folder`] with `home` as the home folder.
pub fn same_folder_at(a: &str, b: &str, home: Option<&Path>) -> bool {
    if a.trim().is_empty() || b.trim().is_empty() {
        return false;
    }
    let fold = |s: &str| {
        if cfg!(windows) {
            s.replace('\\', "/").to_lowercase()
        } else {
            s.to_string()
        }
    };
    let (a, b) = (fold(a), fold(b));
    let (a, b) = (Path::new(&a), Path::new(&b));
    let home = home.map(|h| fold(&h.to_string_lossy()));
    // The root has no parent: `/`, `C:/`.
    let wide =
        |p: &Path| p.parent().is_none() || home.as_deref().is_some_and(|h| p == Path::new(h));
    if wide(a) || wide(b) {
        return false;
    }
    a.starts_with(b) || b.starts_with(a)
}

/// The hub's home folder as the system has it (a link followed, as chats' folders are:
/// `Session::real_folder`), read once.
fn home() -> Option<&'static Path> {
    static HOME: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    HOME.get_or_init(|| crate::places::home().map(|h| crate::places::real(&h)))
        .as_deref()
}

/// `canMessage` for `from` reaching `to`: `true`, `"ask"` or `false`. `free`: chats on the same
/// work reach each other freely (`mcp.sameWorkFree`).
pub fn can_message(reach: Reach, free: bool, chats: &[Chat], from: &Chat, to: &Chat) -> Value {
    if from.key == to.key {
        return json!(false);
    }
    if free && same_work(chats, from, to).is_some() {
        return json!(true);
    }
    match reach {
        Reach::Ask => json!("ask"),
        Reach::Linked => json!(false),
        Reach::All => json!(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat<'a>(key: &'a str, folder: &'a str, team: bool, by: Option<&'a str>) -> Chat<'a> {
        Chat {
            key,
            folder,
            team,
            started_by: by,
            project: None,
        }
    }

    #[test]
    fn chats_on_the_same_work_say_why_in_v2s_order() {
        let chats = [
            chat("hub:1", "/w/app", true, None),
            chat("hub:2", "/w/other", true, None),
            chat("hub:3", "/w/app/sub", false, Some("hub:1")),
            chat("hub:4", "/w/app/sub/deep", false, Some("hub:3")),
            chat("hub:5", "/w/apple", false, None),
            chat("hub:6", "/x", false, None),
            chat("hub:7", "/w/app/lib", false, None),
        ];
        let why = |a: usize, b: usize| same_work(&chats, &chats[a], &chats[b]);
        assert_eq!(why(0, 1), Some("team"), "both on the team");
        assert_eq!(why(0, 2), Some("started"));
        assert_eq!(why(3, 0), Some("started"), "through a chain, either way");
        assert_eq!(why(6, 0), Some("folder"), "one inside the other");
        assert_eq!(why(0, 6), Some("folder"), "either way");
        assert_eq!(why(2, 6), None, "two folders side by side are not one work");
        assert_eq!(why(0, 4), None, "/w/apple is not inside /w/app");
        assert_eq!(why(5, 0), None);
        assert_eq!(why(1, 5), None);
        assert_eq!(why(0, 0), None, "one chat is no pair");
    }

    #[test]
    fn can_message_follows_the_users_setting_for_other_work_only() {
        let chats = [
            chat("hub:1", "/w/app", false, None),
            chat("hub:2", "/w/app", false, None),
            chat("hub:3", "/x", false, None),
        ];
        let can = |r: Reach, a: usize, b: usize| can_message(r, true, &chats, &chats[a], &chats[b]);
        for r in [Reach::Ask, Reach::Linked, Reach::All] {
            assert_eq!(can(r, 0, 1), json!(true), "{r:?}: the same work is free");
            assert_eq!(can(r, 0, 0), json!(false), "{r:?}: one's own chat");
        }
        assert_eq!(can(Reach::Ask, 0, 2), json!("ask"));
        assert_eq!(can(Reach::Linked, 0, 2), json!(false));
        assert_eq!(can(Reach::All, 0, 2), json!(true));
        assert_eq!(Reach::default(), Reach::Ask);
        // mcp.sameWorkFree off: the same work is like any other chat.
        assert_eq!(
            can_message(Reach::Ask, false, &chats, &chats[0], &chats[1]),
            json!("ask")
        );
        assert_eq!(
            can_message(Reach::Linked, false, &chats, &chats[0], &chats[1]),
            json!(false)
        );
        assert_eq!(
            can_message(Reach::All, false, &chats, &chats[0], &chats[1]),
            json!(true)
        );
    }

    #[test]
    fn chats_on_items_of_one_project_are_on_the_same_work() {
        let on = |key, folder, project| Chat {
            key,
            folder,
            team: false,
            started_by: None,
            project,
        };
        let chats = [
            on("hub:1", "/r/.faustian/worktrees/a", Some("/r")),
            on("hub:2", "/r/.faustian/worktrees/b", Some("/r")),
            on("hub:3", "/s/.faustian/worktrees/c", Some("/s")),
            on("hub:4", "/r/.faustian/worktrees/d", None),
        ];
        let why = |a: usize, b: usize| same_work(&chats, &chats[a], &chats[b]);
        assert_eq!(why(0, 1), Some("project"), "two worktrees side by side");
        assert_eq!(why(1, 0), Some("project"));
        assert_eq!(why(0, 2), None, "another project");
        assert_eq!(why(0, 3), None, "a chat on no item");
        assert_eq!(why(3, 3), None);
    }

    #[test]
    fn the_settings_words_are_v2s_and_no_others() {
        for r in [Reach::Ask, Reach::Linked, Reach::All] {
            assert_eq!(Reach::from_word(r.word()), Some(r));
        }
        for w in ["", "Ask", "none", "always", "true"] {
            assert_eq!(Reach::from_word(w), None, "{w:?}");
        }
    }

    #[test]
    fn the_home_folder_and_the_root_are_on_no_ones_work() {
        // v2's sameWorkFolder: a chat opened in the home folder or at a disk's root would count
        // as working on everything under it.
        let home = Some(Path::new("/u/me"));
        assert!(!same_folder_at("/u/me", "/u/me/w", home), "the home");
        assert!(!same_folder_at("/u/me/w", "/u/me", home), "either way");
        assert!(
            !same_folder_at("/u/me", "/u/me", home),
            "even the home itself"
        );
        assert!(!same_folder_at("/", "/w", home), "the root");
        assert!(
            !same_folder_at("/w", "/", None),
            "the root, with no home known"
        );
        assert!(
            same_folder_at("/u/me/w", "/u/me/w/x", home),
            "inside the home: as before"
        );
        assert!(
            same_folder_at("/u", "/u/me/w", home),
            "above the home is no home"
        );
        #[cfg(windows)]
        {
            let home = Some(Path::new(r"C:\Users\Me"));
            assert!(!same_folder_at(r"c:\users\me", r"C:\Users\Me\w", home));
            assert!(!same_folder_at(r"C:\", r"C:\w", home));
        }
    }

    #[test]
    fn a_folder_with_no_path_is_on_no_ones_work() {
        assert!(!same_folder("", "/w"));
        assert!(!same_folder("/w", " "));
        assert!(same_folder("/w/a", "/w/a"));
        assert!(same_folder("/w/a/", "/w/a"));
    }
}
