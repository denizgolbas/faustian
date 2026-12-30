//! Chats on disk: `<root>/chats/<n>.json`, one file per chat (`hub:<n>`), written whole through a
//! temporary file and a rename, owner-only (folder 0700, file 0600). Only under the data root:
//! a chat's content never goes to the log.
//!
//! The file: `{v: 1, key, nickname, account, folder, sessionId?, lastActivity, items, stop?,
//! resetsAt?, queued?, queuedAttachments?, agentTitle?, ...}`; the items are the chat's `ChatPage` items as they are.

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
    /// Closed (in the history, not the open list).
    pub closed: bool,
    /// Its settings to set again on its next agent (`settings`: `[{id, value}]`, written when
    /// it has any; [`crate::chats::settings_of`]).
    pub settings: Vec<(String, String)>,
    /// Its marks (`chat.flag`).
    pub starred: bool,
    pub important: bool,
    /// Started with the team on ([`crate::team`]).
    pub team: bool,
    /// The chats it was handed over from and to (`chat.handover`).
    pub handed_from: Option<Value>,
    pub handed_to: Option<Value>,
    /// The team chat that started it (`startedBy`), and how far down a chain of starts it is
    /// (`teamDepth`, written when not 0).
    pub started_by: Option<Value>,
    pub team_depth: u32,
    /// How its last turn ended ("done", "interrupted" or "limit"; "interrupted" too when it was
    /// saved while a turn ran, so a hub that died meanwhile says the turn was cut short), and
    /// with "limit", when the limit opens again (ms).
    pub stop: Option<String>,
    pub resets_at: Option<i64>,
    /// The messages that waited (`queued`); they come back held.
    pub queued: Vec<String>,
    /// Their attachments, by place (`queuedAttachments`, written when one has any; as the user
    /// item says them, [`crate::attach`]).
    pub queued_attachments: Vec<Vec<Value>>,
    /// The title its agent gave it (`agentTitle`), if any.
    pub agent_title: Option<String>,
    /// The MCP servers turned off for it alone (`mcpOff`) and those given to it although they
    /// go only to the chats they are given to (`mcpOn`): their keys, written when it has any
    /// ([`crate::mcp::servers::Chosen`]).
    pub mcp_off: Vec<String>,
    pub mcp_on: Vec<String>,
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
        for (k, on) in [
            ("closed", self.closed),
            ("starred", self.starred),
            ("important", self.important),
            ("team", self.team),
        ] {
            if on {
                v[k] = json!(true);
            }
        }
        for (k, link) in [
            ("handedFrom", &self.handed_from),
            ("handedTo", &self.handed_to),
            ("startedBy", &self.started_by),
        ] {
            if let Some(l) = link {
                v[k] = l.clone();
            }
        }
        if self.team_depth > 0 {
            v["teamDepth"] = json!(self.team_depth);
        }
        if let Some(stop) = &self.stop {
            v["stop"] = json!(stop);
        }
        if let Some(at) = self.resets_at {
            v["resetsAt"] = json!(at);
        }
        if !self.queued.is_empty() {
            v["queued"] = json!(self.queued);
        }
        if self.queued_attachments.iter().any(|a| !a.is_empty()) {
            v["queuedAttachments"] = json!(self.queued_attachments);
        }
        if let Some(t) = &self.agent_title {
            v["agentTitle"] = json!(t);
        }
        for (k, keys) in [("mcpOff", &self.mcp_off), ("mcpOn", &self.mcp_on)] {
            if !keys.is_empty() {
                v[k] = json!(keys);
            }
        }
        if !self.settings.is_empty() {
            v["settings"] = json!(
                self.settings
                    .iter()
                    .map(|(id, value)| json!({"id": id, "value": value}))
                    .collect::<Vec<_>>()
            );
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
            closed: v["closed"].as_bool() == Some(true),
            settings: v["settings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| Some((o["id"].as_str()?.into(), o["value"].as_str()?.into())))
                .collect(),
            starred: v["starred"].as_bool() == Some(true),
            important: v["important"].as_bool() == Some(true),
            team: v["team"].as_bool() == Some(true),
            handed_from: v.get("handedFrom").filter(|l| l.is_object()).cloned(),
            handed_to: v.get("handedTo").filter(|l| l.is_object()).cloned(),
            started_by: v.get("startedBy").filter(|l| l.is_object()).cloned(),
            team_depth: v["teamDepth"]
                .as_u64()
                .and_then(|d| u32::try_from(d).ok())
                .unwrap_or(0),
            stop: s("stop"),
            resets_at: v["resetsAt"].as_i64(),
            agent_title: s("agentTitle"),
            mcp_off: strings(&v["mcpOff"]),
            mcp_on: strings(&v["mcpOn"]),
            queued: v["queued"]
                .as_array()
                .map(|q| {
                    q.iter()
                        .filter_map(|t| t.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            queued_attachments: v["queuedAttachments"]
                .as_array()
                .map(|q| {
                    q.iter()
                        .map(|a| a.as_array().cloned().unwrap_or_default())
                        .collect()
                })
                .unwrap_or_default(),
        })
    }
}

/// A list of strings as it was written (none when it is not one; what is not a string is
/// skipped).
fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_string))
        .collect()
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
        let body = serde_json::to_vec(&chat.to_json()).map_err(io::Error::other)?;
        self.write(&format!("{n}.json"), &body)
    }

    /// Deletes chat `n`; its number is kept as given ([`Store::last`]), so a later hub does not
    /// give its key to another chat.
    pub fn remove(&self, n: u64) -> io::Result<()> {
        if n > self.last() {
            self.write("last", n.to_string().as_bytes())?;
        }
        match std::fs::remove_file(self.path(n)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// The highest number of a chat removed (0: none).
    pub fn last(&self) -> u64 {
        std::fs::read_to_string(self.dir.join("last"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    }

    /// Writes `name` in the folder (0700) as a 0600 file, through a temporary file and a rename.
    fn write(&self, name: &str, body: &[u8]) -> io::Result<()> {
        faustian_hub_life::paths::ensure_private_dir(&self.dir)?;
        let path = self.dir.join(name);
        let tmp = self.dir.join(format!("{name}.{}.tmp", std::process::id()));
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
            f.write_all(body)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &path).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    /// Every saved chat, by number; a file that cannot be read is left out (and named in
    /// `skipped`, without its content). A temporary file a hub left behind when it was killed
    /// before its rename (`<name>.<pid>.tmp`, [`Store::write`]) is removed: this is the hub's
    /// start, before it writes anything, and no other hub writes in its root.
    pub fn load_all(&self) -> (Vec<Saved>, Vec<PathBuf>) {
        let (mut chats, mut skipped) = (Vec::new(), Vec::new());
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return (chats, skipped);
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let left_behind = name
                .strip_suffix(".tmp")
                .and_then(|s| s.rsplit_once('.'))
                .is_some_and(|(_, pid)| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()));
            if left_behind {
                let _ = std::fs::remove_file(&p);
                continue;
            }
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

    #[test]
    fn a_removed_chat_is_gone_and_its_number_stays_given() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        assert_eq!(store.last(), 0);
        for n in [1, 2, 3] {
            store.save(&chat(n)).unwrap();
        }
        store.remove(3).unwrap();
        store.remove(1).unwrap();
        let (left, skipped) = store.load_all();
        assert_eq!(
            left.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(),
            ["hub:2"]
        );
        assert!(skipped.is_empty(), "the number file is not a chat");
        assert_eq!(store.last(), 3, "the highest number removed");
        store.remove(9).unwrap();
        assert_eq!(store.last(), 9, "one never saved is no error");
    }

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
            closed: n == 2,
            // Its settings, its model first, to set again on its next agent.
            settings: if n == 10 {
                vec![
                    ("model".into(), "opus".into()),
                    ("mode".into(), "plan".into()),
                ]
            } else {
                Vec::new()
            },
            starred: n == 1,
            important: n == 3,
            team: n == 2,
            handed_from: (n == 2).then(
                || json!({"chat": "hub:1", "name": "Chat 1", "title": "Fix it", "account": "a"}),
            ),
            handed_to: (n == 10)
                .then(|| json!({"chat": "hub:11", "name": "Chat 11", "account": "b"})),
            started_by: (n == 2)
                .then(|| json!({"chat": "hub:1", "name": "Chat 1", "closed": true})),
            team_depth: if n == 2 { 1 } else { 0 },
            stop: Some(if n == 10 { "limit" } else { "interrupted" }.into()),
            resets_at: (n == 10).then_some(1767225600000),
            queued: if n == 10 {
                vec!["then this".into()]
            } else {
                Vec::new()
            },
            queued_attachments: if n == 10 {
                vec![vec![
                    json!({"kind": "file", "name": "a.txt", "path": "/w/a.txt"}),
                ]]
            } else {
                Vec::new()
            },
            agent_title: (n == 10).then(|| "Fix the login page".into()),
            mcp_off: if n == 10 {
                vec!["faustian::a".into()]
            } else {
                Vec::new()
            },
            mcp_on: if n == 10 {
                vec!["mcpjson:/work:b".into()]
            } else {
                Vec::new()
            },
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
        // A hub killed before its rename left its temporary file: removed, not read.
        let left = dir.path().join("chats/2.json.99999.tmp");
        std::fs::write(&left, "{half").unwrap();

        let (chats, skipped) = store.load_all();
        assert_eq!(
            chats,
            vec![again, chat(10)],
            "by number; the last save wins"
        );
        assert_eq!(skipped, vec![dir.path().join("chats/7.json")]);
        assert!(!left.exists(), "the left temporary file is removed");
        assert!(
            dir.path().join("chats/notes.txt").exists(),
            "nothing else is"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir.path().join("chats")), 0o700);
            assert_eq!(mode(&dir.path().join("chats/2.json")), 0o600);
        }
    }
}
