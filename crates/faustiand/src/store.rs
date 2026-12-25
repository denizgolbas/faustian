//! Chats on disk: `<root>/chats/<n>.json`, one file per chat (`hub:<n>`), written whole through a
//! temporary file and a rename, owner-only (folder 0700, file 0600). Only under the data root:
//! a chat's content never goes to the log.
//!
//! The file: `{v: 1, key, nickname, account, folder, sessionId?, lastActivity, items}`; the items
//! are the chat's `ChatPage` items as they are.

use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const VERSION: u64 = 1;

/// A chat as saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub key: String,
    pub nickname: String,
    pub account: String,
    pub folder: String,
    /// The agent's last session (for resuming it).
    pub session_id: Option<String>,
    pub last_activity: u64,
    pub items: Vec<Value>,
}

impl Saved {
    fn to_json(&self) -> Value {
        let mut v = json!({
            "v": VERSION,
            "key": self.key,
            "nickname": self.nickname,
            "account": self.account,
            "folder": self.folder,
            "lastActivity": self.last_activity,
            "items": self.items,
        });
        if let Some(s) = &self.session_id {
            v["sessionId"] = json!(s);
        }
        v
    }

    fn from_json(v: &Value) -> Option<Saved> {
        if v["v"].as_u64()? != VERSION {
            return None;
        }
        let s = |k: &str| v[k].as_str().map(str::to_string);
        Some(Saved {
            key: s("key")?,
            nickname: s("nickname")?,
            account: s("account")?,
            folder: s("folder")?,
            session_id: s("sessionId"),
            last_activity: v["lastActivity"].as_u64().unwrap_or(0),
            items: v["items"].as_array()?.clone(),
        })
    }
}

/// `hub:<n>` → `n` (the chats this hub numbers; others, like test chats, are not saved).
pub fn number_of(key: &str) -> Option<u64> {
    key.strip_prefix("hub:")?.parse().ok()
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(root: &Path) -> Store {
        Store {
            dir: root.join("chats"),
        }
    }

    fn path(&self, n: u64) -> PathBuf {
        self.dir.join(format!("{n}.json"))
    }

    /// Writes `chat` (a `hub:<n>` chat; others are skipped).
    pub fn save(&self, chat: &Saved) -> io::Result<()> {
        let Some(n) = number_of(&chat.key) else {
            return Ok(());
        };
        faustian_hub_life::paths::ensure_private_dir(&self.dir)?;
        let path = self.path(n);
        let tmp = self
            .dir
            .join(format!("{n}.json.{}.tmp", std::process::id()));
        let body = serde_json::to_vec(&chat.to_json()).map_err(io::Error::other)?;
        match std::fs::remove_file(&tmp) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        {
            let mut o = OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                o.mode(0o600);
            }
            let mut f = o.open(&tmp)?;
            f.write_all(&body)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &path).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    /// Every saved chat, by number; a file that cannot be read is left out (and named in
    /// `skipped`, without its content).
    pub fn load_all(&self) -> (Vec<Saved>, Vec<PathBuf>) {
        let (mut chats, mut skipped) = (Vec::new(), Vec::new());
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return (chats, skipped);
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(n) = name
                .strip_suffix(".json")
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            let saved = std::fs::read(&p)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .and_then(|v| Saved::from_json(&v))
                .filter(|s| number_of(&s.key) == Some(n));
            match saved {
                Some(s) => chats.push(s),
                None => skipped.push(p),
            }
        }
        chats.sort_by_key(|s| number_of(&s.key));
        (chats, skipped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(n: u64) -> Saved {
        Saved {
            key: format!("hub:{n}"),
            nickname: format!("Chat {n}"),
            account: "claude".into(),
            folder: "/work".into(),
            session_id: Some("s-1".into()),
            last_activity: 5,
            items: vec![
                json!({"kind": "user", "id": "a", "n": 0, "rev": 0, "time": 1, "text": "hi"}),
            ],
        }
    }

    #[test]
    fn chats_come_back_as_they_were_saved_and_bad_files_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        assert_eq!(store.load_all().0, Vec::<Saved>::new(), "no folder yet");
        store.save(&chat(2)).unwrap();
        store.save(&chat(10)).unwrap();
        let mut again = chat(2);
        again
            .items
            .push(json!({"kind": "agent", "id": "b", "n": 1, "rev": 3, "time": 2, "text": "yo"}));
        store.save(&again).unwrap();
        store
            .save(&Saved {
                key: "c1".into(),
                ..chat(1)
            })
            .unwrap();
        std::fs::write(dir.path().join("chats/7.json"), "{not json").unwrap();
        std::fs::write(dir.path().join("chats/notes.txt"), "x").unwrap();

        let (chats, skipped) = store.load_all();
        assert_eq!(
            chats,
            vec![again, chat(10)],
            "by number; the last save wins"
        );
        assert_eq!(skipped, vec![dir.path().join("chats/7.json")]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir.path().join("chats")), 0o700);
            assert_eq!(mode(&dir.path().join("chats/2.json")), 0o600);
        }
    }
}
