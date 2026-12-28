//! The last chat the window opened (`<root>/app/last-chat.json`), so that the app opens it again
//! when it starts. A chat key alone is not enough: the hub's keys (`hub:N`) start again at 1 in
//! a new hub, so the account and the folder must match too.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    pub chat: String,
    pub account: String,
    pub folder: String,
}

/// Where the last chat is kept under the data root.
pub fn path(root: &Path) -> PathBuf {
    root.join("app").join("last-chat.json")
}

/// Keeps `last` (a temporary file, then a rename: a crash leaves the old one or the new one).
pub fn save(root: &Path, last: &Last) -> std::io::Result<()> {
    let file = path(root);
    let dir = file.parent().expect("the file has a folder");
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("last-chat.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(last).expect("plain strings"))?;
    std::fs::rename(&tmp, &file)
}

/// The kept last chat, if there is a readable one. One that cannot be read is moved aside to
/// `last-chat.json.bak` ([`crate::kept::read`]): no chat is opened again.
pub fn load(root: &Path) -> Option<Last> {
    crate::kept::read(&path(root))
}

impl Last {
    /// Whether a `chats.list` entry is this chat: same key, account and folder.
    pub fn is(&self, summary: &Value) -> bool {
        summary["key"] == self.chat.as_str()
            && summary["account"] == self.account.as_str()
            && summary["folder"] == self.folder.as_str()
    }

    /// This chat among `chats.list`'s entries, if the hub still has it.
    pub fn find(&self, chats: &Value) -> bool {
        chats
            .as_array()
            .is_some_and(|list| list.iter().any(|c| self.is(c)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn last() -> Last {
        Last {
            chat: "hub:2".into(),
            account: "claude".into(),
            folder: "/work/a".into(),
        }
    }

    #[test]
    fn it_is_kept_and_read_back_and_a_bad_file_is_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), None);
        save(dir.path(), &last()).unwrap();
        assert_eq!(load(dir.path()), Some(last()));
        let other = Last {
            chat: "hub:5".into(),
            ..last()
        };
        save(dir.path(), &other).unwrap();
        assert_eq!(load(dir.path()), Some(other));
        // Unreadable: none, and its bytes moved aside to last-chat.json.bak.
        std::fs::write(path(dir.path()), b"{not json").unwrap();
        assert_eq!(load(dir.path()), None);
        assert!(!path(dir.path()).exists());
        let bak = dir.path().join("app").join("last-chat.json.bak");
        assert_eq!(std::fs::read(&bak).unwrap(), b"{not json");
        // Kept again: a good file beside the old bytes.
        save(dir.path(), &last()).unwrap();
        assert_eq!(load(dir.path()), Some(last()));
        assert_eq!(std::fs::read(&bak).unwrap(), b"{not json");
    }

    #[test]
    fn a_chat_matches_only_with_its_key_account_and_folder() {
        let l = last();
        let same =
            json!({"key": "hub:2", "account": "claude", "folder": "/work/a", "state": "idle"});
        assert!(l.find(&json!([{"key": "hub:1"}, same])));
        // A new hub's hub:2 is another chat.
        assert!(!l.find(&json!([{"key": "hub:2", "account": "claude", "folder": "/work/b"}])));
        assert!(!l.find(&json!([{"key": "hub:2", "account": "work", "folder": "/work/a"}])));
        assert!(!l.find(&json!([])));
        assert!(!l.find(&json!({"chats": []})));
    }
}
