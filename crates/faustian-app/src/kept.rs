//! The window's panes and their layout as they were (`<root>/app/panes.json`), so that the app
//! lays them out again when it starts: the panes in the layout's order, and the focused one. Each
//! chat is kept with its account and folder, as [`crate::last`] keeps one: a new hub's keys
//! (`hub:N`) start again at 1.

use crate::last::Last;
use crate::panes::Layout;
use fa_islands::limits::MAX_PANES;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// [`Layout::as_str`]'s name.
    pub layout: String,
    /// The panes in the layout's order.
    pub panes: Vec<Last>,
    /// Which of them was focused (shown): its index; none in a file from before it was kept,
    /// which shows the first.
    #[serde(default)]
    pub focused: Option<usize>,
}

/// Where the panes are kept under the data root.
pub fn path(root: &Path) -> PathBuf {
    root.join("app").join("panes.json")
}

/// Keeps `kept` (a temporary file, then a rename: a crash leaves the old one or the new one).
pub fn save(root: &Path, kept: &Kept) -> std::io::Result<()> {
    let file = path(root);
    let dir = file.parent().expect("the file has a folder");
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("panes.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(kept).expect("plain strings"))?;
    std::fs::rename(&tmp, &file)
}

/// The kept panes, if there is a readable file. One that cannot be read is moved aside to
/// `panes.json.bak` ([`read`]), and the app starts as if there were none.
pub fn load(root: &Path) -> Option<Kept> {
    read(&path(root))
}

/// What one of the app's own files keeps (`app/panes.json`, `app/window.json`,
/// `app/last-chat.json`), if it is there and reads as that. One whose bytes do not is moved
/// aside to `<name>.bak` (the bytes kept, not lost; an older `.bak` goes), and none is read: the
/// app starts clean for that part and writes the file anew when it next keeps it. There is no
/// last good copy to go back to. A file that is not there, or that the system will not give,
/// is none and stays where it is.
pub fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let bytes = std::fs::read(file).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(kept) => Some(kept),
        Err(_) => {
            let mut bak = file.as_os_str().to_owned();
            bak.push(".bak");
            let _ = std::fs::rename(file, PathBuf::from(bak));
            None
        }
    }
}

impl Kept {
    /// The panes' chats that the hub still has (`chats.list`'s entries), in their order, at
    /// most `ui.maxPanes`' highest value ([`MAX_PANES`]`.max`: the window makes them a stack
    /// when they are more than the limit now), each once; the layout (the grid for a name it does not know); and
    /// the focused one, if it is among them.
    pub fn found(&self, chats: &Value) -> (Vec<String>, Layout, Option<String>) {
        let mut found: Vec<String> = Vec::new();
        for p in &self.panes {
            if found.len() < MAX_PANES.max as usize && p.find(chats) && !found.contains(&p.chat) {
                found.push(p.chat.clone());
            }
        }
        let focused = self
            .focused
            .and_then(|i| self.panes.get(i))
            .map(|p| p.chat.clone())
            .filter(|c| found.contains(c));
        (
            found,
            Layout::parse(&self.layout).unwrap_or_default(),
            focused,
        )
    }
}

/// `chats` (in the layout's order) as kept, `focused` the shown one: each with its account and
/// folder from `chats.list`'s entries; one the list does not have is left out.
pub fn of(chats: &[String], layout: Layout, focused: Option<&str>, list: &Value) -> Kept {
    let rows = list.as_array().map(Vec::as_slice).unwrap_or_default();
    let panes = chats
        .iter()
        .filter_map(|c| {
            let row = rows.iter().find(|r| r["key"] == c.as_str())?;
            Some(Last {
                chat: c.clone(),
                account: row["account"].as_str()?.to_string(),
                folder: row["folder"].as_str()?.to_string(),
            })
        })
        .collect::<Vec<Last>>();
    let focused = focused.and_then(|f| panes.iter().position(|p| p.chat == f));
    Kept {
        layout: layout.as_str().to_string(),
        panes,
        focused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(key: &str, folder: &str) -> Value {
        json!({"key": key, "account": "claude", "folder": folder, "state": "idle"})
    }

    #[test]
    fn they_are_kept_with_their_account_and_folder_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), None);
        let list = json!([row("hub:1", "/a"), row("hub:2", "/b"), row("hub:3", "/a")]);
        let chats = ["hub:3".to_string(), "hub:1".into(), "hub:9".into()];
        let kept = of(&chats, Layout::Stack, Some("hub:1"), &list);
        // hub:9 is not in the list: left out.
        assert_eq!(kept.panes.len(), 2);
        assert_eq!(kept.panes[0].folder, "/a");
        assert_eq!(kept.focused, Some(1));
        save(dir.path(), &kept).unwrap();
        assert_eq!(load(dir.path()), Some(kept.clone()));
        assert_eq!(
            kept.found(&list),
            (
                vec!["hub:3".to_string(), "hub:1".into()],
                Layout::Stack,
                Some("hub:1".to_string())
            )
        );
        // A file from before the focused one was kept: none, so the first is shown.
        std::fs::write(
            path(dir.path()),
            br#"{"layout":"grid","panes":[{"chat":"hub:1","account":"claude","folder":"/a"}]}"#,
        )
        .unwrap();
        assert_eq!(load(dir.path()).map(|k| k.focused), Some(None));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("app")).unwrap();
        std::fs::write(path(dir.path()), b"{not json").unwrap();
        assert_eq!(load(dir.path()), None);
        assert!(!path(dir.path()).exists());
        let bak = dir.path().join("app").join("panes.json.bak");
        assert_eq!(std::fs::read(bak).unwrap(), b"{not json");
    }

    #[test]
    fn only_the_chats_the_hub_still_has_come_back_in_their_order() {
        let pane = |chat: &str, folder: &str| Last {
            chat: chat.into(),
            account: "claude".into(),
            folder: folder.into(),
        };
        let kept = Kept {
            layout: "nonsense".into(),
            panes: vec![
                pane("hub:2", "/a"),
                pane("hub:1", "/a"),
                pane("hub:3", "/a"),
            ],
            focused: Some(1),
        };
        // A new hub's hub:1 is in another folder: another chat, and the focused one is gone.
        let list = json!([row("hub:1", "/b"), row("hub:2", "/a"), row("hub:3", "/a")]);
        assert_eq!(
            kept.found(&list),
            (
                vec!["hub:2".to_string(), "hub:3".into()],
                Layout::Grid,
                None
            )
        );
        // More than six (the window makes them a stack), at most `ui.maxPanes`' highest, 64;
        // each once.
        let many = Kept {
            focused: None,
            layout: "grid".into(),
            panes: (1..=70)
                .map(|i| pane(&format!("hub:{i}"), "/a"))
                .chain([pane("hub:1", "/a")])
                .collect(),
        };
        let list: Vec<Value> = (1..=70).map(|i| row(&format!("hub:{i}"), "/a")).collect();
        let (found, _, _) = many.found(&json!(list));
        assert_eq!(found.len(), 64);
        assert_eq!(found[0], "hub:1");
    }
}
