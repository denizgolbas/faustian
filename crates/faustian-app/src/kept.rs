//! The window's panes and their layout as they were (`<root>/app/panes.json`), so that the app
//! lays them out again when it starts: the shown chat first, then each beside it in order. Each
//! chat is kept with its account and folder, as [`crate::last`] keeps one: a new hub's keys
//! (`hub:N`) start again at 1.

use crate::last::Last;
use crate::panes::{Layout, MAX_PANES};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// [`Layout::as_str`]'s name.
    pub layout: String,
    /// The shown chat first, then the panes beside it.
    pub panes: Vec<Last>,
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
/// `panes.json.bak` (seen, not lost), and the app starts as if there were none.
pub fn load(root: &Path) -> Option<Kept> {
    let file = path(root);
    let bytes = std::fs::read(&file).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(kept) => Some(kept),
        Err(_) => {
            let _ = std::fs::rename(&file, file.with_extension("json.bak"));
            None
        }
    }
}

impl Kept {
    /// The panes' chats that the hub still has (`chats.list`'s entries), in their order, at
    /// most [`MAX_PANES`], each once; and the layout (the grid for a name it does not know).
    pub fn found(&self, chats: &Value) -> (Vec<String>, Layout) {
        let mut found: Vec<String> = Vec::new();
        for p in &self.panes {
            if found.len() < MAX_PANES && p.find(chats) && !found.contains(&p.chat) {
                found.push(p.chat.clone());
            }
        }
        (found, Layout::parse(&self.layout).unwrap_or_default())
    }
}

/// `chats` (the shown one first) as kept: each with its account and folder from `chats.list`'s
/// entries; one the list does not have is left out.
pub fn of(chats: &[String], layout: Layout, list: &Value) -> Kept {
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
        .collect();
    Kept {
        layout: layout.as_str().to_string(),
        panes,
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
        let kept = of(&chats, Layout::Stack, &list);
        // hub:9 is not in the list: left out.
        assert_eq!(kept.panes.len(), 2);
        assert_eq!(kept.panes[0].folder, "/a");
        save(dir.path(), &kept).unwrap();
        assert_eq!(load(dir.path()), Some(kept.clone()));
        assert_eq!(
            kept.found(&list),
            (vec!["hub:3".to_string(), "hub:1".into()], Layout::Stack)
        );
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
        };
        // A new hub's hub:1 is in another folder: another chat.
        let list = json!([row("hub:1", "/b"), row("hub:2", "/a"), row("hub:3", "/a")]);
        assert_eq!(
            kept.found(&list),
            (vec!["hub:2".to_string(), "hub:3".into()], Layout::Grid)
        );
        // At most six, each once.
        let many = Kept {
            layout: "grid".into(),
            panes: (1..=8)
                .map(|i| pane(&format!("hub:{i}"), "/a"))
                .chain([pane("hub:1", "/a")])
                .collect(),
        };
        let list: Vec<Value> = (1..=8).map(|i| row(&format!("hub:{i}"), "/a")).collect();
        let (found, _) = many.found(&json!(list));
        assert_eq!(found.len(), MAX_PANES);
        assert_eq!(found[0], "hub:1");
    }
}
