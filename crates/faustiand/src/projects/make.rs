//! Making a project (dvvkc0): `project.create`, as v2's `create` makes one. In a folder that
//! exists and has no project yet: `project.json` (v2's keys, in v2's order), `.gitattributes`
//! (the logs merge as a union), the goal as its root item and its log, and the project's runtime
//! file in the home (`{folder, items}`, the user's only), so the home finds it again. In the
//! repository (`.faustian/project/`), or in the home with the runtime (`personal`). A folder
//! whose project the user took off the list gets it back as it was (`restored`), never written
//! over. The answer is the project's snapshot.
//!
//! For now the Faustian app's only (`project_create_ui_only` to any other connection, refused in
//! [`super::call`]): which folders an agent may make a project in comes with v2's rules, later.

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
        let dir = if personal {
            base.join(&id)
        } else {
            Path::new(f).join(".faustian").join("project")
        };
        if plain::is_file(&dir.join("project.json")) {
            return Some((id, file, personal));
        }
    }
    None
}

/// `project.create`: the snapshot of the project made, or of the one brought back.
pub fn call(home: Option<&Path>, args: &Map<String, Value>) -> Result<Value, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let given = args.get("folder").and_then(Value::as_str).unwrap_or("");
    let folder = crate::places::plain(resolve(Path::new(&text(Some(&json!(given)), 10000))));
    // A folder, followed through a link as v2's statSync does.
    if given.is_empty() || !std::fs::metadata(&folder).is_ok_and(|m| m.is_dir()) {
        return Err(bad("the folder does not exist"));
    }
    let title = frontmatter::js_trim(&text(args.get("title"), 200)).to_string();
    if title.is_empty() {
        return Err(bad("a project needs a title"));
    }
    let base = home
        .map(|h| h.join(".faustian").join("projects"))
        .ok_or_else(|| failed("no home folder to keep the project's runtime in"))?;
    // Taken off the list: back as it was, its files kept and the call's other arguments unused.
    if let Some((id, file, _)) = hidden_in(&base, &folder) {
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
    if all.list.iter().any(|p| same_path(&p.folder, &folder)) {
        return Err(bad("this folder already has a project"));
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
    let config = json!({
        "v": 1, "id": id, "title": title, "root": root, "baseBranch": base_branch,
        "review": "always", "depsNeed": "accepted", "branching": "nested",
        "defaults": {"tool": "claude", "mode": "default"},
    });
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
        ("createdBy", json!("user")),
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
    entry.insert("by".into(), json!("user"));
    entry.insert("kind".into(), json!("created"));
    entry.insert("title".into(), json!(title));
    write::append_log(&dir, &root, entry)?;
    let all = Projects::discover(home, &[]);
    let p = all
        .list
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| failed(format!("the project {id} could not be read again")))?;
    Ok(p.snapshot())
}
