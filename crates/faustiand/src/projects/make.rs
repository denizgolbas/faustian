//! Making a project (dvvkc0): `project.create`, as v2's `create` makes one. In a folder that
//! exists and has no project yet: `project.json` (v2's keys, in v2's order), `.gitattributes`
//! (the logs merge as a union), the goal as its root item and its log, and the project's runtime
//! file in the home (`{folder, items}`, the user's only), so the home finds it again. In the
//! repository (`.faustian/project/`), or in the home with the runtime (`personal`). A folder
//! whose project the user took off the list gets it back as it was (`restored`), never written
//! over. The answer is the project's snapshot.
//!
//! The Faustian app makes one with `project.create`, and so does the user's terminal once the
//! hub knows its process is the user's (o29j8t; `project_create_ui_only` to any other
//! connection, refused in [`super::call`]). An agent makes one through the team socket
//! ([`for_agent`], v2's `createForAgent`): only while the user lets agents make projects
//! (`mayCreateProjects`, off unless the user turns it on), only in its own folder, one inside
//! it, or a folder the user's chats work in (v2's `agentFolder`), never the home itself nor
//! Faustian's own data, and never bringing back a project the user took off the list. Who made
//! it is written as v2 writes it: `createdBy` in `project.json` and on the goal, the agent and
//! its chat in the goal's log.

use super::edit::text;
use super::model;
use super::write::{self, bad, failed};
use super::{Projects, frontmatter, plain, resolve, same_path, start, truthy};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The ops this module answers.
pub const OPS: [&str; 1] = ["project.create"];

/// A project the user took off the list in `folder` (v2's `hiddenIn`): its id, its runtime file
/// and whether its files are in the home.
fn hidden_in(base: &Path, folder: &Path) -> Option<(String, PathBuf, bool)> {
    let mut ids: Vec<String> = std::fs::read_dir(base)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    ids.sort();
    for id in ids {
        let file = base.join(&id).join("runtime.json");
        let Some(Value::Object(r)) = plain::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
        else {
            continue;
        };
        let Some(Value::String(f)) = r.get("folder") else {
            continue;
        };
        if !r.get("hidden").is_some_and(truthy) || !same_path(Path::new(f), folder) {
            continue;
        }
        let personal = plain::is_file(&base.join(&id).join("project.json"));
        // Its folder as the hub says it: a `/` after Windows' `\\?\` is no separator there.
        let dir = if personal {
            base.join(&id)
        } else {
            resolve(Path::new(f)).join(".faustian").join("project")
        };
        if plain::is_file(&dir.join("project.json")) {
            return Some((id, file, personal));
        }
    }
    None
}

/// An agent that makes a project (v2's `who`): its name, and its chat's key.
pub struct Agent {
    pub name: String,
    pub chat: String,
}

/// `project.create`: the snapshot of the project made, or of the one brought back. A refusal
/// keeps v2's words with a code for the page (`project_folder_missing {folder}`,
/// `project_title_needed`, `project_exists {folder, id}`).
pub fn call(home: Option<&Path>, args: &Map<String, Value>) -> Result<Value, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    make(home, args, None)
}

/// The chat that asks for a project (v2's `chat`): its key, nickname and folder.
pub struct Caller<'a> {
    pub key: &'a str,
    pub nickname: &'a str,
    pub cwd: &'a str,
}

fn not_allowed(code: &str, args: Value, why: impl std::fmt::Display) -> HubError {
    let mut e = HubError::new(
        faustian_proto::ErrorCode::Refused,
        format!("not allowed: {why}"),
    );
    e.detail = json!({"code": code, "args": args}).as_object().cloned();
    e
}

/// The real path of `p`, or `p` as written when it has none (v2's `realOf`).
fn real_of(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| resolve(p))
}

/// The folder an agent asked for, or why it may not have it (v2's `agentFolder`): compared as
/// the system does, links followed. Never the home itself (v2's own rule); else
/// [`crate::agent_folder::check`]'s, the one `start_agent` follows: `known`, the folders of the
/// chats it may reach; `data`, Faustian's own data, never a project.
fn agent_folder(
    raw: Option<&Value>,
    chat: &Caller,
    home: &Path,
    known: &[String],
    data: &Path,
) -> Result<PathBuf, HubError> {
    let text = frontmatter::js_trim(&super::edit::text(raw, 2000)).to_string();
    if text.is_empty() {
        return Err(bad("the folder is required"));
    }
    let expanded = match text.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with(['/', '\\']) => home.join(&rest[1..]),
        _ => PathBuf::from(&text),
    };
    let folder = crate::places::plain(resolve(&expanded));
    let Ok(real) = std::fs::canonicalize(&folder) else {
        return Err(bad(format!(
            "the folder {text} does not exist; an agent cannot create folders for a project, so pick one that exists"
        )));
    };
    if !real.is_dir() {
        return Err(bad(format!("{text} is not a folder")));
    }
    let home_real = real_of(home);
    if same_path(&real, &home_real) {
        return Err(not_allowed(
            "project_create_home",
            json!({}),
            "an agent may not make the home folder a project",
        ));
    }
    // The rest is start_agent's rule (crate::agent_folder), said in v2's words.
    let never = crate::agent_folder::Never::new(Some(home), data);
    match crate::agent_folder::check(Path::new(chat.cwd), &real, known, &never) {
        Ok(()) => {}
        Err(crate::agent_folder::Outside::Data) => {
            return Err(not_allowed(
                "project_create_data",
                json!({"folder": text}),
                format!("{text} is Faustian's own data"),
            ));
        }
        Err(_) => {
            return Err(not_allowed(
                "project_create_outside",
                json!({"folder": text, "cwd": chat.cwd}),
                format!(
                    "an agent creates a project only in its own folder ({}) or a folder inside it, or in a folder open in Faustian (list_projects); {text} is neither",
                    chat.cwd
                ),
            ));
        }
    }
    Ok(folder)
}

/// An agent's `project.create` (v2's `createForAgent`): refused while `may` (the user's
/// `mayCreateProjects`) is off; the folder as [`agent_folder`] allows it; made as
/// [`call`] makes it, the agent named as its maker.
pub fn for_agent(
    home: Option<&Path>,
    args: &Map<String, Value>,
    chat: &Caller,
    known: &[String],
    data: &Path,
    may: bool,
) -> Result<Value, HubError> {
    if !may {
        return Err(not_allowed(
            "project_create_off",
            json!({}),
            "agents may not create projects (faustian.projects.agentsMayCreate is off)",
        ));
    }
    if chat.cwd.is_empty() {
        return Err(not_allowed(
            "project_create_outside",
            json!({}),
            "only the user and the agents inside Faustian create projects",
        ));
    }
    let home_dir = home.ok_or_else(|| failed("no home folder to keep the project's runtime in"))?;
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let folder = agent_folder(args.get("folder"), chat, home_dir, known, data)?;
    let mut args = args.clone();
    args.insert("folder".into(), json!(folder.to_string_lossy()));
    let personal = args.get("personal").is_some_and(truthy);
    args.insert("personal".into(), json!(personal));
    let name =
        frontmatter::js_trim(&super::edit::text(Some(&json!(chat.nickname)), 100)).to_string();
    let name = if name.is_empty() {
        if chat.key.is_empty() {
            "agent".to_string()
        } else {
            chat.key.to_string()
        }
    } else {
        name
    };
    let who = Agent {
        name,
        chat: chat.key.to_string(),
    };
    make(home, &args, Some(&who))
}

/// [`call`]'s and [`for_agent`]'s making, `who` the agent when one asks.
fn make(
    home: Option<&Path>,
    args: &Map<String, Value>,
    who: Option<&Agent>,
) -> Result<Value, HubError> {
    let given = args.get("folder").and_then(Value::as_str).unwrap_or("");
    let folder = crate::places::plain(resolve(Path::new(&text(Some(&json!(given)), 10000))));
    // A folder, followed through a link as v2's statSync does.
    if given.is_empty() || !std::fs::metadata(&folder).is_ok_and(|m| m.is_dir()) {
        return Err(write::bad_coded(
            "project_folder_missing",
            json!({"folder": given}),
            "the folder does not exist",
        ));
    }
    let title = frontmatter::js_trim(&text(args.get("title"), 200)).to_string();
    if title.is_empty() {
        return Err(write::bad_coded(
            "project_title_needed",
            json!({}),
            "a project needs a title",
        ));
    }
    let base = home
        .map(|h| h.join(".faustian").join("projects"))
        .ok_or_else(|| failed("no home folder to keep the project's runtime in"))?;
    // Taken off the list: back as it was, its files kept and the call's other arguments unused.
    if let Some((id, file, _)) = hidden_in(&base, &folder) {
        if who.is_some() {
            return Err(not_allowed(
                "project_create_removed",
                json!({}),
                "this folder has a project the user removed from the list; only the user brings it back",
            ));
        }
        let old = plain::read(&file).ok();
        let mut r: Map<String, Value> = old
            .as_deref()
            .and_then(|b| serde_json::from_slice(b).ok())
            .unwrap_or_default();
        r.remove("hidden");
        r.insert("folder".into(), json!(folder.to_string_lossy()));
        if !matches!(r.get("items"), Some(Value::Object(_))) {
            r.insert("items".into(), json!({}));
        }
        start::save_runtime(&file, old.as_deref(), &r)?;
        let all = Projects::discover(home, &[]);
        let p = all
            .list
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| failed(format!("the project {id} could not be read again")))?;
        let mut snap = p.snapshot();
        snap["restored"] = json!(true);
        return Ok(snap);
    }
    let all = Projects::discover(home, &[folder.to_string_lossy().into_owned()]);
    if let Some(p) = all.list.iter().find(|p| same_path(&p.folder, &folder)) {
        return Err(write::bad_coded(
            "project_exists",
            json!({"folder": folder.to_string_lossy(), "id": p.id}),
            "this folder already has a project",
        ));
    }
    let mut taken: HashSet<String> = all.list.iter().map(|p| p.id.clone()).collect();
    if let Ok(rd) = std::fs::read_dir(&base) {
        taken.extend(
            rd.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned()),
        );
    }
    let id = model::new_id(&taken);
    let personal = args.get("personal").is_some_and(truthy);
    let dir = if personal {
        base.join(&id)
    } else {
        folder.join(".faustian").join("project")
    };
    let root = model::new_id(&HashSet::new());
    let base_branch = Some(text(args.get("baseBranch"), 200))
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| "main".into());
    // v2's keys in v2's order; what the call cannot give, v2's defaults.
    let mut config = json!({
        "v": 1, "id": id, "title": title, "root": root, "baseBranch": base_branch,
        "review": "always", "depsNeed": "accepted", "branching": "nested",
        "defaults": {"tool": "claude", "mode": "default"},
    });
    if let Some(w) = who {
        config["createdBy"] = json!({"agent": w.name, "chat": w.chat});
    }
    let made = |e: std::io::Error| failed(format!("the project's folder could not be made: {e}"));
    if personal {
        faustian_hub_life::paths::ensure_private_dir(&base).map_err(made)?;
        faustian_hub_life::paths::ensure_private_dir(&dir).map_err(made)?;
        faustian_hub_life::paths::ensure_private_dir(&dir.join("items")).map_err(made)?;
    } else {
        std::fs::create_dir_all(dir.join("items")).map_err(made)?;
    }
    let config_text = serde_json::to_string_pretty(&config).unwrap_or_default() + "\n";
    write::replace(&dir.join("project.json"), None, &config_text)?;
    let attributes = dir.join(".gitattributes");
    let was = plain::read(&attributes).ok();
    write::replace(&attributes, was.as_deref(), "*.jsonl merge=union\n")?;
    let runtime_file = base.join(&id).join("runtime.json");
    let runtime = json!({"folder": folder.to_string_lossy(), "items": {}});
    let old = plain::read(&runtime_file).ok();
    start::save_runtime(
        &runtime_file,
        old.as_deref(),
        runtime.as_object().expect("an object"),
    )?;
    // The goal: v2's `writeItem` of the root, its empty fields left out.
    let now = write::now_iso();
    let fields: Vec<(&str, Value)> = vec![
        ("id", json!(root)),
        ("order", json!("n")),
        ("title", json!(title)),
        ("status", json!("todo")),
        ("flags", json!([])),
        ("owner", json!("user")),
        ("createdBy", json!(who.map_or("user", |w| w.name.as_str()))),
        ("created", json!(now)),
        ("updated", json!(now)),
        ("rev", json!(1)),
    ];
    let body = frontmatter::Body {
        description: text(args.get("goal"), 10000),
        criteria: Vec::new(),
        result: String::new(),
    };
    let item = write::set_body(&write::set_fields("---\n---\n", &fields)?, &body)?;
    write::replace(&dir.join("items").join(format!("{root}.md")), None, &item)?;
    let mut entry = Map::new();
    let by = who.map_or_else(|| "user".to_string(), |w| format!("agent {}", w.name));
    entry.insert("by".into(), json!(by));
    entry.insert("kind".into(), json!("created"));
    entry.insert("title".into(), json!(title));
    if let Some(w) = who.filter(|w| !w.chat.is_empty()) {
        entry.insert("chat".into(), json!(w.chat));
    }
    write::append_log(&dir, &root, entry)?;
    let all = Projects::discover(home, &[]);
    let p = all
        .list
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| failed(format!("the project {id} could not be read again")))?;
    Ok(p.snapshot())
}
