//! HUB-31: MCP clients outside Faustian (Claude Desktop, Claude Code in a terminal, Codex,
//! Cursor), as v2 had them (extension/remote/agents.js). Each has a client token the user gave
//! it; the hub keeps only the token's SHA-256, with the client's name and grants, in
//! `R/remote/clients.json` (v2's file, taken as it is: migrate/v2-files.toml `adopt`). Such a
//! client runs `faustiand mcp` with the token in [`TOKEN_ENV`]; the hub knows it by the hash at
//! every call, so a removed client is cut off at once.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The variable an outside client's `faustiand mcp` reads its client token from (v2's).
pub const TOKEN_ENV: &str = "FAUSTIAN_MCP_TOKEN";

/// What an outside client may be given (v2's `GRANTS`), and what it may do until the user
/// changes it (v2's `DEFAULT_GRANTS`: reading and messaging).
pub const GRANTS: [(&str, bool); 7] = [
    ("read", true),
    ("message", true),
    ("autoChats", false),
    ("start", false),
    ("permissions", false),
    ("jobs", false),
    ("jobsAdmin", false),
];

/// The team ops an outside client reaches in this version; the others refuse it with
/// [`not_yet`] until they come (HUB-31's next steps: messages, starts, the rest).
pub const CLIENT_OPS: [&str; 2] = ["team.list", "team.read"];

/// How often a client's `lastSeen` is written while it keeps calling (v2: once a minute).
const SEEN_EVERY_MS: u64 = 60_000;

/// An outside client as a caller: its id and name, and the grants it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub id: String,
    pub name: String,
    pub grants: Vec<&'static str>,
}

impl Client {
    /// v2's words when `grant` is not among the client's grants for op `name`, or none.
    pub fn refusal(&self, name: &str, grant: &str) -> Option<String> {
        (!self.grants.contains(&grant))
            .then(|| format!("not allowed: {name} needs the {grant} grant"))
    }
}

/// The token's hash as clients.json keeps it (v2's `hashOf`: SHA-256, lowercase hex).
pub fn hash_of(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The outside clients of a data root: clients.json read once, written again when a client's
/// `lastSeen` moves. The records are kept as they were, fields this version does not know
/// among them.
pub struct Clients {
    path: PathBuf,
    records: Mutex<Vec<Value>>,
}

impl Clients {
    /// Those of the data root `root` (none when its file is missing or not a list).
    pub fn load(root: &Path) -> Self {
        let path = root.join("remote").join("clients.json");
        let records = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        Clients {
            path,
            records: Mutex::new(records),
        }
    }

    /// The client `token` is the token of, now; its `lastSeen` set to `now_ms` (and written,
    /// at most once a minute).
    pub fn who(&self, token: &str, now_ms: u64) -> Option<Client> {
        if token.is_empty() {
            return None;
        }
        let hash = hash_of(token);
        let mut records = self.records.lock().unwrap();
        let r = records.iter_mut().find(|r| {
            r["hash"]
                .as_str()
                .is_some_and(|h| crate::team::same_token(h, &hash))
        })?;
        let client = client_of(r);
        let seen = r["lastSeen"].as_u64().unwrap_or(0);
        if now_ms.saturating_sub(seen) >= SEEN_EVERY_MS
            && let Some(o) = r.as_object_mut()
        {
            o.insert("lastSeen".into(), json!(now_ms));
            let body = serde_json::to_vec_pretty(&*records).unwrap_or_default();
            // Noting when it was seen is not worth failing its call for.
            let _ = crate::private_file::write_private(&self.path, &body);
        }
        Some(client)
    }
}

fn client_of(r: &Value) -> Client {
    let empty = Map::new();
    let given = r["grants"].as_object().unwrap_or(&empty);
    Client {
        id: r["id"].as_str().unwrap_or("").to_string(),
        name: r["name"].as_str().unwrap_or("").to_string(),
        grants: GRANTS
            .iter()
            .filter(|(g, default)| given.get(*g).and_then(Value::as_bool).unwrap_or(*default))
            .map(|(g, _)| *g)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_known_by_its_hash_and_its_grants_are_v2s() {
        // v2's hashOf("abc"), as crypto.createHash('sha256') gives it.
        assert_eq!(
            hash_of("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("remote")).unwrap();
        let file = dir.path().join("remote").join("clients.json");
        std::fs::write(
            &file,
            json!([
                {"id": "c1", "name": "Desk", "hash": hash_of("abc"), "created": 1,
                    "grants": {"read": true, "message": false, "jobs": true}, "kept": "as is"},
                {"id": "c2", "name": "Old", "hash": hash_of("def")},
            ])
            .to_string(),
        )
        .unwrap();
        let clients = Clients::load(dir.path());
        let desk = clients.who("abc", 100_000).expect("known");
        assert_eq!(desk.name, "Desk");
        assert_eq!(desk.grants, ["read", "jobs"]);
        assert_eq!(
            desk.refusal("chat.send", "message").as_deref(),
            Some("not allowed: chat.send needs the message grant")
        );
        assert_eq!(desk.refusal("chats.list", "read"), None);
        // No grants written: v2's defaults.
        assert_eq!(
            clients.who("def", 100_000).unwrap().grants,
            ["read", "message"]
        );
        assert_eq!(clients.who("abd", 100_000), None);
        assert_eq!(clients.who("", 100_000), None);

        // Seen: written, the token nowhere, what it did not know kept; not again within a minute.
        let text = std::fs::read_to_string(&file).unwrap();
        let after: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(after[0]["lastSeen"], 100_000);
        assert_eq!(after[0]["kept"], "as is");
        assert!(!text.contains("\"abc\""), "{text}");
        clients.who("abc", 130_000);
        let again: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(again[0]["lastSeen"], 100_000);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }
}
