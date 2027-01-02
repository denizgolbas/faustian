//! HUB-31: MCP clients outside Faustian (Claude Desktop, Claude Code in a terminal, Codex,
//! Cursor), as v2 had them (extension/remote/agents.js). Each has a client token the user gave
//! it; the hub keeps only the token's SHA-256, with the client's name and grants, in
//! `R/remote/clients.json` (v2's file, taken as it is: migrate/v2-files.toml `adopt`). Such a
//! client runs `faustiand mcp` with the token in [`TOKEN_ENV`]; the hub knows it by the hash at
//! every call, so a removed client is cut off at once. The app connects, changes and removes
//! them (`mcpClients.*`, its own connection only); a new client's token is given once, in the
//! answer that made it.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The variable an outside client's `faustiand mcp` reads its client token from (v2's).
pub const TOKEN_ENV: &str = "FAUSTIAN_MCP_TOKEN";

/// What an outside client may be given (v2's `GRANTS`), and what it may do until the user
/// changes it (v2's `DEFAULT_GRANTS`: reading and messaging).
pub const GRANTS: [(&str, bool); 8] = [
    ("read", true),
    ("message", true),
    ("autoChats", false),
    ("start", false),
    ("permissions", false),
    ("jobs", false),
    ("jobsAdmin", false),
    // Not v2's (98k3ly): changing the MCP servers, each change an owner card.
    ("mcpServers", false),
];

/// The team ops an outside client reaches, each as its grant allows (v2's table);
/// `project.create`'s grant is an agent's alone.
pub const CLIENT_OPS: [&str; 27] = [
    "team.list",
    "team.read",
    "team.accounts",
    "team.projects",
    "team.limits",
    "team.send",
    "team.wait",
    "team.stopTurn",
    "team.flag",
    "team.option",
    "team.start",
    "team.permission",
    "team.mcpServers",
    "team.chatMcp",
    "team.mcpAdd",
    "team.mcpEdit",
    "team.mcpSet",
    "team.mcpRemove",
    "team.chatMcpSet",
    // v2's, not in v3 yet (crate::mcp::NOT_YET): listed by their grants, refused not_yet.
    "team.machines",
    "team.jobs",
    "team.runJob",
    "team.jobHistory",
    "team.run",
    "team.cancelRun",
    "team.createJob",
    "team.updateJob",
];

/// How often a client's `lastSeen` is written while it keeps calling (v2: once a minute).
const SEEN_EVERY_MS: u64 = 60_000;

/// The most of a client's name that is kept (v2's).
const NAME_MAX: usize = 60;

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
    /// The open team connections of each client, by its id (shared with their [`Online`]s).
    online: Arc<Mutex<HashMap<String, usize>>>,
    /// Moved on at each removal, so the connections of the one removed end at once.
    removed: tokio::sync::watch::Sender<u64>,
}

/// A client's open connection, counted while it is kept ([`Clients::joined`]). It owns its share
/// of the count, so it can be taken where the connection opens and kept by the task that watches
/// it.
pub struct Online {
    online: Arc<Mutex<HashMap<String, usize>>>,
    id: String,
}

impl Drop for Online {
    fn drop(&mut self) {
        let mut online = self.online.lock().unwrap();
        if let Some(n) = online.get_mut(&self.id) {
            *n -= 1;
            if *n == 0 {
                online.remove(&self.id);
            }
        }
    }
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
            online: Arc::default(),
            removed: tokio::sync::watch::channel(0).0,
        }
    }

    /// Counts a connection of client `id` open while the guard is kept.
    pub fn joined(&self, id: &str) -> Online {
        *self
            .online
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_default() += 1;
        Online {
            online: self.online.clone(),
            id: id.to_string(),
        }
    }

    /// Changes at each removal ([`Clients::remove`]).
    pub fn removals(&self) -> tokio::sync::watch::Receiver<u64> {
        self.removed.subscribe()
    }

    /// The name of client `id`, while it is one.
    pub fn name_of(&self, id: &str) -> Option<String> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .and_then(|r| r["name"].as_str().map(str::to_string))
    }

    /// Whether `token` is still a client's (one connection asks after a removal).
    pub fn knows(&self, token: &str) -> bool {
        let hash = hash_of(token);
        self.records.lock().unwrap().iter().any(|r| {
            r["hash"]
                .as_str()
                .is_some_and(|h| crate::team::same_token(h, &hash))
        })
    }

    /// `mcpClients.list`: each one as the app shows it, never its hash.
    pub fn list(&self) -> Value {
        let online = self.online.lock().unwrap();
        let rows: Vec<Value> = self
            .records
            .lock()
            .unwrap()
            .iter()
            .map(|r| {
                let c = client_of(r);
                json!({"id": c.id, "name": c.name, "grants": grants_of(&c.grants),
                    "created": r["created"].as_u64().unwrap_or(0),
                    "lastSeen": r["lastSeen"].as_u64().unwrap_or(0),
                    "online": online.get(&c.id).copied().unwrap_or(0)})
            })
            .collect();
        json!({"clients": rows})
    }

    /// What [`Clients::add`] would add, as an owner card shows it (98k3ly): its name and grants,
    /// nothing written and no token made.
    pub fn to_add(name: &str, grants: Option<&Map<String, Value>>) -> Result<Value, String> {
        let name = kept_name(name)?;
        Ok(json!({"name": name, "grants": clean(&Map::new(), grants)}))
    }

    /// What [`Clients::update`] would make of client `id`'s grants, as an owner card shows it:
    /// its name and its grants then, nothing written.
    pub fn to_update(&self, id: &str, grants: &Map<String, Value>) -> Result<Value, String> {
        let records = self.records.lock().unwrap();
        let r = records
            .iter()
            .find(|r| r["id"] == id)
            .ok_or("no such client")?;
        let empty = Map::new();
        let now = clean(r["grants"].as_object().unwrap_or(&empty), Some(grants));
        Ok(json!({"client": id, "name": r["name"], "grants": now}))
    }

    /// Client `id` as an owner card names it before removing it: its id and name.
    pub fn to_remove(&self, id: &str) -> Result<Value, String> {
        let name = self.name_of(id).ok_or("no such client")?;
        Ok(json!({"client": id, "name": name}))
    }

    /// `mcpClients.add`: a new client named `name` with `grants` (v2's defaults for those not
    /// given), at `now_ms`. Its token is in the answer only; the file has its hash.
    pub fn add(
        &self,
        name: &str,
        grants: Option<&Map<String, Value>>,
        now_ms: u64,
    ) -> Result<Value, String> {
        let name = kept_name(name)?;
        let secret = faustian_link::auth::new_nonce().map_err(|e| e.to_string())?;
        let token = format!("fmcp_{secret}");
        let id = faustian_link::auth::new_nonce().map_err(|e| e.to_string())?[..12].to_string();
        let given = clean(&Map::new(), grants);
        let mut records = self.records.lock().unwrap();
        records.push(
            json!({"id": id, "name": name, "hash": hash_of(&token), "grants": given,
            "created": now_ms, "lastSeen": 0}),
        );
        self.save(&records)?;
        Ok(json!({"id": id, "name": name, "token": token}))
    }

    /// `mcpClients.update`: the grants given change, the others stay.
    pub fn update(&self, id: &str, grants: &Map<String, Value>) -> Result<Value, String> {
        let mut records = self.records.lock().unwrap();
        let r = records
            .iter_mut()
            .find(|r| r["id"] == id)
            .ok_or("no such client")?;
        let empty = Map::new();
        let now = clean(r["grants"].as_object().unwrap_or(&empty), Some(grants));
        r["grants"] = now.clone();
        self.save(&records)?;
        Ok(json!({"id": id, "grants": now}))
    }

    /// `mcpClients.remove`: gone from the file, and its connections are told to end.
    pub fn remove(&self, id: &str) -> Result<Value, String> {
        let mut records = self.records.lock().unwrap();
        let before = records.len();
        records.retain(|r| r["id"] != id);
        if records.len() == before {
            return Err("no such client".into());
        }
        self.save(&records)?;
        drop(records);
        self.removed.send_modify(|n| *n += 1);
        Ok(json!({}))
    }

    fn save(&self, records: &[Value]) -> Result<(), String> {
        let body = serde_json::to_vec_pretty(records).map_err(|e| e.to_string())?;
        crate::private_file::write_private(&self.path, &body).map_err(|e| e.to_string())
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

/// Now, in ms since the epoch (as clients.json's `created` and `lastSeen` are).
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// A client's name as kept: trimmed, [`NAME_MAX`] characters at most, not empty.
fn kept_name(name: &str) -> Result<String, String> {
    let name: String = name.trim().chars().take(NAME_MAX).collect();
    if name.is_empty() {
        return Err("a name is needed".into());
    }
    Ok(name)
}

/// Every grant as true or false: `given`'s where it says, else `was`'s, else v2's default.
fn clean(was: &Map<String, Value>, given: Option<&Map<String, Value>>) -> Value {
    Value::Object(
        GRANTS
            .iter()
            .map(|(g, default)| {
                let on = given
                    .and_then(|m| m.get(*g))
                    .or_else(|| was.get(*g))
                    .and_then(Value::as_bool)
                    .unwrap_or(*default);
                ((*g).to_string(), json!(on))
            })
            .collect(),
    )
}

/// `grants` (those on) as the app reads them: every grant, true or false.
fn grants_of(on: &[&str]) -> Value {
    Value::Object(
        GRANTS
            .iter()
            .map(|(g, _)| ((*g).to_string(), json!(on.contains(g))))
            .collect(),
    )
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
