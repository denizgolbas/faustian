//! Work-item projects (dvvkc0), read as v2 keeps them so v2 and v3 share the same files:
//!
//! - in a repository: `<folder>/.faustian/project/{project.json, items/<id>.md, items/<id>.log.jsonl}`;
//! - personal: `~/.faustian/projects/<id>/{project.json, items/...}`;
//! - per computer: `~/.faustian/projects/<id>/runtime.json` (the item's chats, account, worktree).
//!
//! Reading: `project.list`, `project.overview`, `item.get` answer as v2's projects
//! service does (`extension/workitems/service.js`), and `project.snapshot` (v3) gives a window the
//! whole project as v2 sent it to its windows; reading writes nothing. [`write`] sets an item's
//! status, touching only its status, updated and rev lines and adding to its log.
//!
//! What the hub reads is only a project's own files: a link (symlink) from `.faustian` down is
//! not followed ([`plain`]), and only the Faustian app (the `ui` connection) may give `folders`
//! to look in, so an agent cannot have the hub read a folder of its choosing.

pub mod agent;
pub mod close;
pub mod commit;
pub mod create;
pub mod edit;
pub mod forget;
pub mod frontmatter;
pub mod git;
pub mod lines;
pub mod make;
pub mod model;
pub mod plain;
pub mod plan;
pub mod prompt;
pub mod remove;
pub mod roles;
pub mod settings;
pub mod start;
pub mod watch;
pub mod write;

use faustian_hub_wire::HubError;
use faustian_proto::ErrorCode;
use model::{Entry, Item, Items};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The ops this module answers: reading, then [`write`]'s.
pub const OPS: [&str; 23] = [
    "project.list",
    "project.overview",
    "project.snapshot",
    "item.get",
    "item.setStatus",
    "item.accept",
    "item.reopen",
    "item.drop",
    "item.answer",
    "item.edit",
    "item.move",
    "items.update",
    "items.create",
    "item.delete",
    "project.create",
    "project.delete",
    "project.forget",
    "plan.accept",
    "plan.discard",
    "plan.versions",
    "plan.saveVersion",
    "plan.dropVersion",
    "project.commit",
];

/// Lines of an item's log `item.get` gives.
const LOG_LINES: usize = 50;

pub struct Project {
    pub id: String,
    pub dir: PathBuf,
    pub folder: PathBuf,
    pub personal: bool,
    pub config: Map<String, Value>,
    pub runtime: Map<String, Value>,
    pub items: Items,
    /// The item files' texts as read, in one number: another one means they changed.
    pub texts: u64,
}

/// A JSON file of the home's (`runtime.json`): the user's own, read as it is.
fn read_json(file: &Path) -> Option<Value> {
    let text = std::fs::read(file).ok()?;
    serde_json::from_slice(&text).ok()
}

fn is_project_id(s: &str) -> bool {
    (4..=32).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// A path made full as Node's `path.resolve` does (no symlinks followed), as v2 says it: on
/// Windows without the `\\?\` a path read with `canonicalize` has (`\\?\C:\…` is `C:\…`),
/// so the same folder is one project however it was given.
fn resolve(p: &Path) -> PathBuf {
    let p = &crate::places::plain(p.to_path_buf());
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    let mut out = PathBuf::new();
    for c in full.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

fn same_path(a: &Path, b: &Path) -> bool {
    let (a, b) = (resolve(a), resolve(b));
    if cfg!(any(windows, target_os = "macos")) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// The projects this computer knows: those of its runtime files (a project taken off the list
/// is left out), then those in `folders`.
pub struct Projects {
    base: PathBuf,
    pub list: Vec<Project>,
}

impl Projects {
    /// `home`: the user's home; projects are kept under `~/.faustian/projects`, as v2 keeps them.
    pub fn discover(home: Option<&Path>, folders: &[String]) -> Projects {
        Self::discover_with(home, folders, true)
    }

    /// [`Projects::discover`]; `items`: whether their items are read too.
    fn discover_with(home: Option<&Path>, folders: &[String], items: bool) -> Projects {
        let base = home
            .map(|h| h.join(".faustian").join("projects"))
            .unwrap_or_default();
        let mut me = Projects {
            base,
            list: Vec::new(),
        };
        let mut ids: Vec<String> = match std::fs::read_dir(&me.base) {
            Ok(rd) if !me.base.as_os_str().is_empty() => rd
                .filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect(),
            _ => Vec::new(),
        };
        ids.sort();
        for id in ids {
            let Some(Value::Object(runtime)) = read_json(&me.base.join(&id).join("runtime.json"))
            else {
                continue;
            };
            // Said without Windows' `\\?\`: git and agents are given paths made from it.
            let folder = match runtime.get("folder") {
                Some(Value::String(f)) if !f.is_empty() => crate::places::plain(PathBuf::from(f)),
                _ => continue,
            };
            if runtime.get("hidden").is_some_and(truthy) {
                continue;
            }
            let personal = me.base.join(&id);
            if plain::is_dir(&personal) && plain::is_file(&personal.join("project.json")) {
                me.load(&personal, &folder, true, items);
            } else if let Some(dir) = repo_project(&folder) {
                me.load(&dir, &folder, false, items);
            }
        }
        for folder in folders.iter().filter(|f| !f.is_empty()) {
            let folder = crate::places::plain(resolve(Path::new(folder)));
            if let Some(dir) = repo_project(&folder) {
                me.load(&dir, &folder, false, items);
            }
        }
        me
    }

    fn load(&mut self, dir: &Path, folder: &Path, personal: bool, items: bool) {
        let config = plain::read(&dir.join("project.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        let Some(Value::Object(config)) = config else {
            return;
        };
        let Some(id) = config
            .get("id")
            .and_then(Value::as_str)
            .filter(|i| is_project_id(i))
        else {
            return;
        };
        if self.list.iter().any(|p| p.id == id) {
            return;
        }
        let mut runtime = match read_json(&self.base.join(id).join("runtime.json")) {
            Some(Value::Object(r)) if !self.base.as_os_str().is_empty() => r,
            _ => Map::new(),
        };
        if runtime.get("hidden").is_some_and(truthy) {
            return;
        }
        runtime.remove("hidden");
        if !matches!(runtime.get("items"), Some(Value::Object(_))) {
            runtime.insert("items".into(), json!({}));
        }
        runtime.insert("folder".into(), json!(folder.to_string_lossy()));
        let (items, texts) = if items {
            read_items(&dir.join("items"))
        } else {
            (Items::new(), 0)
        };
        self.list.push(Project {
            id: id.to_string(),
            dir: dir.to_path_buf(),
            folder: folder.to_path_buf(),
            personal,
            config,
            runtime,
            items,
            texts,
        });
    }

    /// A project by its id, folder or (unique) title; with none given, the only one there is.
    fn project_of(&self, r: Option<&str>) -> Result<&Project, HubError> {
        if let Some(text) = r {
            let text = frontmatter::js_trim(text);
            if let Some(p) = self.list.iter().find(|p| p.id == text) {
                return Ok(p);
            }
            if let Some(p) = self
                .list
                .iter()
                .find(|p| same_path(&p.folder, Path::new(text)))
            {
                return Ok(p);
            }
            let lower = text.to_lowercase();
            let titled: Vec<&Project> = self
                .list
                .iter()
                .filter(|p| p.title_raw().to_lowercase() == lower)
                .collect();
            if let [p] = titled[..] {
                return Ok(p);
            }
            return Err(not_found("project", format!("no project {text}")));
        }
        match &self.list[..] {
            [p] => Ok(p),
            [] => Err(not_found("project", "no project is open")),
            _ => Err(HubError::new(
                ErrorCode::BadArgs,
                "which project? give its id, folder or title",
            )),
        }
    }

    /// The project an item op is about: an item id names its project too.
    fn project_for_item(&self, args: &Map<String, Value>) -> Result<&Project, HubError> {
        let project = args.get("project").and_then(Value::as_str);
        if project.is_none()
            && let Some(item) = args.get("item").and_then(Value::as_str)
        {
            let owners: Vec<&Project> = self
                .list
                .iter()
                .filter(|p| p.items.contains_key(item))
                .collect();
            if let [p] = owners[..] {
                return Ok(p);
            }
        }
        self.project_of(project)
    }
}

/// Each project the hub would read now, by id, with its folder (`.faustian/project`, or the
/// personal one under the home): what [`watch`] watches. Its items are not read.
pub fn dirs(home: Option<&Path>, folders: &[String]) -> Vec<(String, PathBuf)> {
    Projects::discover_with(home, folders, false)
        .list
        .into_iter()
        .map(|p| (p.id, p.dir))
        .collect()
}

/// A repository's project, `<folder>/.faustian/project`, when it is there: folders themselves
/// (not links to elsewhere) and a `project.json` that is a file itself.
fn repo_project(folder: &Path) -> Option<PathBuf> {
    let faustian = folder.join(".faustian");
    let dir = faustian.join("project");
    (plain::is_dir(&faustian) && plain::is_dir(&dir) && plain::is_file(&dir.join("project.json")))
        .then_some(dir)
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn not_found(what: &str, msg: impl Into<String>) -> HubError {
    let mut e = HubError::new(ErrorCode::NotFound, msg);
    e.detail = json!({"what": what}).as_object().cloned();
    e
}

/// Every `*.md` in `dir`, by id; a link, or what is not a plain file, is left out. With them,
/// their texts in one number ([`Project::texts`]).
pub(super) fn read_items(dir: &Path) -> (Items, u64) {
    use std::hash::{Hash, Hasher};
    let mut items = Items::new();
    let mut texts = std::collections::BTreeMap::new();
    let said = |texts: &std::collections::BTreeMap<String, Vec<u8>>| {
        let mut h = std::hash::DefaultHasher::new();
        texts.hash(&mut h);
        h.finish()
    };
    if !plain::is_dir(dir) {
        return (items, said(&texts));
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (items, said(&texts));
    };
    for e in rd.filter_map(Result::ok) {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".md") else {
            continue;
        };
        let full = e.path();
        let Ok(bytes) = plain::read(&full) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let path = format!("items/{name}");
        items.insert(
            id.to_string(),
            model::read_item(&text, id, &full.to_string_lossy(), &path),
        );
        texts.insert(id.to_string(), bytes);
    }
    let texts = said(&texts);
    (items, texts)
}

impl Project {
    fn title_raw(&self) -> &str {
        self.config
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    fn title(&self) -> String {
        match self.config.get("title") {
            Some(v) if truthy(v) => v.as_str().map_or_else(|| v.to_string(), str::to_string),
            _ => self.id.clone(),
        }
    }

    fn root_id(&self) -> String {
        if let Some(Value::String(r)) = self.config.get("root")
            && self.items.contains_key(r)
        {
            return r.clone();
        }
        if let Some(root) = self
            .items
            .values()
            .filter_map(Entry::item)
            .find(|i| i.parent.is_none())
        {
            return root.id.clone();
        }
        match self.config.get("root") {
            Some(v) if truthy(v) => v.as_str().map_or_else(|| v.to_string(), str::to_string),
            _ => String::new(),
        }
    }

    fn deps_need(&self) -> &str {
        match self.config.get("depsNeed") {
            Some(Value::String(s)) if !s.is_empty() => s,
            _ => "accepted",
        }
    }

    fn runtime_item(&self, id: &str) -> Option<&Map<String, Value>> {
        self.runtime.get("items")?.get(id)?.as_object()
    }

    fn chats(&self, id: &str) -> Vec<&Map<String, Value>> {
        self.runtime_item(id)
            .and_then(|r| r.get("chats"))
            .and_then(Value::as_array)
            .map(|l| l.iter().filter_map(Value::as_object).collect())
            .unwrap_or_default()
    }

    /// A chat was ever started to work on the item.
    fn own_work(&self, id: &str) -> bool {
        self.chats(id)
            .iter()
            .any(|c| c.get("role").and_then(Value::as_str) == Some("worker"))
    }

    /// The item waits for the user: a question it asked. (A chat of it waiting on a permission
    /// counts too: the files do not know it, the hub adds it to a snapshot, `Hub::items_live`.)
    fn needs_you(&self, id: &str) -> bool {
        self.runtime_item(id)
            .and_then(|r| r.get("question"))
            .is_some_and(truthy)
    }

    fn rollup(&self, root: &str) -> std::collections::HashMap<String, model::Progress> {
        model::rollup(&self.items, root, &|id| self.own_work(id), &|id| {
            self.needs_you(id)
        })
    }

    fn runtime_json(&self, id: &str) -> Value {
        let Some(r) = self.runtime_item(id) else {
            return Value::Null;
        };
        let mut out = Map::new();
        for k in ["account", "worktree", "base", "question"] {
            if let Some(v) = r.get(k) {
                out.insert(k.into(), v.clone());
            }
        }
        let chats: Vec<Value> = self
            .chats(id)
            .iter()
            .map(|c| {
                let mut m = Map::new();
                for k in ["sessionId", "account", "nickname", "role", "started"] {
                    if let Some(v) = c.get(k) {
                        m.insert(k.into(), v.clone());
                    }
                }
                for k in ["ended", "closed"] {
                    let v = c.get(k).filter(|v| truthy(v)).cloned();
                    m.insert(k.into(), v.unwrap_or(Value::Null));
                }
                m.insert(
                    "mayAccept".into(),
                    json!(c.get("mayAccept").is_some_and(truthy)),
                );
                // v3: the hub's chat (`item.start`), for a page to open it.
                if let Some(chat) = c.get("chat").filter(|v| v.is_string()) {
                    m.insert("chat".into(), chat.clone());
                }
                // What the chat is doing now: the files do not know it; the hub's answer to
                // `project.snapshot` says it (`Hub::items_live`).
                m.insert("live".into(), Value::Null);
                Value::Object(m)
            })
            .collect();
        out.insert("chats".into(), Value::Array(chats));
        Value::Object(out)
    }

    /// The whole project for a window (v2's `snapshot`).
    pub fn snapshot(&self) -> Value {
        let root = self.root_id();
        let idx = model::index(&self.items, &root);
        let roll = self.rollup(&root);
        let items: Vec<Value> = self
            .items
            .iter()
            .map(|(id, e)| match e {
                Entry::Error {
                    error,
                    file,
                    path,
                    line,
                    code,
                    args,
                } => {
                    // v2's id, error and file; then what a page says it with (v3).
                    let mut m = Map::new();
                    m.insert("id".into(), json!(id));
                    m.insert("error".into(), json!(error));
                    m.insert("file".into(), json!(file));
                    m.insert("path".into(), json!(path));
                    if let Some(n) = line {
                        m.insert("line".into(), json!(n));
                    }
                    m.insert("code".into(), json!(code));
                    m.insert("args".into(), args.clone());
                    Value::Object(m)
                }
                Entry::Item(it) => {
                    let mut m = it.public();
                    m.insert(
                        "number".into(),
                        json!(idx.numbers.get(id).cloned().unwrap_or_default()),
                    );
                    m.insert(
                        "progress".into(),
                        roll.get(id).cloned().unwrap_or_default().to_json(),
                    );
                    m.insert(
                        "blocked".into(),
                        json!(model::blockers(&self.items, it, self.deps_need())),
                    );
                    m.insert("needsYou".into(), json!(self.needs_you(id)));
                    m.insert("runtime".into(), self.runtime_json(id));
                    // v3's: what its agent starts with, for the page to set (`item.set`).
                    if !it.settings.is_empty() {
                        m.insert("settings".into(), Value::Object(it.settings.clone()));
                    }
                    Value::Object(m)
                }
            })
            .collect();
        json!({
            "id": self.id,
            "title": self.title(),
            "folder": self.folder.to_string_lossy(),
            "personal": self.personal,
            "dir": self.dir.to_string_lossy(),
            "config": self.config,
            "rootId": root,
            // First read; [`call_seen`] says how many changes the hub has seen since.
            "seq": 1,
            "items": items,
        })
    }

    /// One line of `project.list` (v2's `summary`).
    fn summary(&self) -> Value {
        let root = self.root_id();
        let roll = self.rollup(&root);
        let r = self
            .items
            .contains_key(&root)
            .then(|| roll.get(&root))
            .flatten();
        json!({
            "id": self.id,
            "title": self.title(),
            "folder": self.folder.to_string_lossy(),
            "personal": self.personal,
            "items": self.items.len(),
            "progress": r.map(model::Progress::text).unwrap_or_default(),
            "complete": r.is_some_and(|r| r.complete),
        })
    }

    /// An item by id, outline number or a unique title prefix.
    fn item_of(&self, r: Option<&str>) -> Result<&Item, HubError> {
        let Some(text) = r.filter(|r| !r.is_empty()) else {
            return Err(HubError::new(
                ErrorCode::BadArgs,
                "which item? give its id, number or title",
            ));
        };
        let text = frontmatter::js_trim(text);
        let mut found = self.items.get_key_value(text);
        if found.is_none() {
            let idx = model::index(&self.items, &self.root_id());
            found = idx
                .numbers
                .iter()
                .find(|(_, n)| n.as_str() == text)
                .and_then(|(id, _)| self.items.get_key_value(id));
        }
        if found.is_none() {
            let lower = text.to_lowercase();
            let hits: Vec<&Item> = self
                .items
                .values()
                .filter_map(Entry::item)
                .filter(|i| i.title.to_lowercase().starts_with(&lower))
                .collect();
            let exact: Vec<&&Item> = hits
                .iter()
                .filter(|i| i.title.to_lowercase() == lower)
                .collect();
            if let [i] = exact[..] {
                return Ok(i);
            }
            match hits[..] {
                [i] => return Ok(i),
                [] => {}
                _ => {
                    let some: Vec<String> = hits
                        .iter()
                        .take(5)
                        .map(|i| format!("{} ({})", i.title, i.id))
                        .collect();
                    return Err(HubError::new(
                        ErrorCode::Ambiguous,
                        format!("{text} names {} items: {}", hits.len(), some.join(", ")),
                    ));
                }
            }
        }
        match found {
            None => {
                let mut e = not_found("item", format!("no item {text}"));
                if let Some(d) = e.detail.as_mut() {
                    d.insert("code".into(), json!("item_unknown"));
                    d.insert("args".into(), json!({"ref": text}));
                }
                Err(e)
            }
            Some((id, Entry::Error { error, .. })) => Err(HubError::new(
                ErrorCode::Failed,
                format!("the file of item {id} cannot be read ({error}); fix it by hand"),
            )),
            Some((_, Entry::Item(i))) => Ok(i),
        }
    }

    /// The tree under an item (or the goal), `depth` levels down (v2's `overview`).
    fn overview(&self, from: Option<&Item>, depth: u64) -> Value {
        let root = self.root_id();
        let idx = model::index(&self.items, &root);
        let roll = self.rollup(&root);
        let deps_need = self.deps_need();
        fn node(
            p: &Project,
            id: &str,
            it: Option<&Item>,
            level: u64,
            depth: u64,
            cx: (
                &model::Index,
                &std::collections::HashMap<String, model::Progress>,
                &str,
            ),
        ) -> Value {
            let (idx, roll, deps_need) = cx;
            let mut m = Map::new();
            m.insert("id".into(), json!(id));
            m.insert(
                "number".into(),
                json!(idx.numbers.get(id).cloned().unwrap_or_default()),
            );
            match it {
                Some(it) => {
                    m.insert("title".into(), json!(it.title));
                    m.insert("status".into(), json!(it.status));
                    if !it.flags.is_empty() {
                        m.insert("flags".into(), json!(it.flags));
                    }
                    if it.draft {
                        m.insert("draft".into(), json!(true));
                    }
                }
                None => {
                    // The goal has no file yet: the project's title.
                    if let Some(t) = p.config.get("title") {
                        m.insert("title".into(), t.clone());
                    }
                    m.insert("status".into(), json!("todo"));
                }
            }
            let r = roll.get(id);
            if let Some(r) = r.filter(|r| r.total > 0) {
                m.insert("progress".into(), json!(r.text()));
            }
            m.insert("complete".into(), json!(r.is_some_and(|r| r.complete)));
            if it.is_some_and(|it| !model::blockers(&p.items, it, deps_need).is_empty()) {
                m.insert("blocked".into(), json!(true));
            }
            if p.needs_you(id) {
                m.insert("needsYou".into(), json!(true));
            }
            let kids = idx.children_of(id);
            if !kids.is_empty() {
                let children = if level < depth {
                    Value::Array(
                        kids.iter()
                            .map(|c| {
                                let ci = p.items.get(c).and_then(Entry::item);
                                node(p, c, ci, level + 1, depth, cx)
                            })
                            .collect(),
                    )
                } else {
                    json!(format!("{} more", kids.len()))
                };
                m.insert("children".into(), children);
            }
            Value::Object(m)
        }
        let start = from.or_else(|| self.items.get(&root).and_then(Entry::item));
        let start_id = start.map_or(root.as_str(), |i| i.id.as_str());
        let tree = node(self, start_id, start, 0, depth, (&idx, &roll, deps_need));
        let mut project = Map::new();
        project.insert("id".into(), json!(self.id));
        if let Some(t) = self.config.get("title") {
            project.insert("title".into(), t.clone());
        }
        project.insert("folder".into(), json!(self.folder.to_string_lossy()));
        let mut out = Map::new();
        out.insert("project".into(), Value::Object(project));
        out.insert("tree".into(), tree);
        let errors: Vec<Value> = self
            .items
            .iter()
            .filter_map(|(id, e)| match e {
                Entry::Error { error, .. } => Some(json!({"id": id, "error": error})),
                Entry::Item(_) => None,
            })
            .collect();
        if !errors.is_empty() {
            out.insert("errors".into(), Value::Array(errors));
        }
        Value::Object(out)
    }

    /// One item with what an agent working on it reads (v2's `detail`).
    fn detail(&self, it: &Item) -> Value {
        let root = self.root_id();
        let idx = model::index(&self.items, &root);
        let brief = |x: &Item| {
            let mut m = Map::new();
            m.insert("id".into(), json!(x.id));
            m.insert(
                "number".into(),
                json!(idx.numbers.get(&x.id).cloned().unwrap_or_default()),
            );
            m.insert("title".into(), json!(x.title));
            m.insert("status".into(), json!(x.status));
            if !x.body.result.is_empty() {
                m.insert("result".into(), json!(x.body.result));
            }
            Value::Object(m)
        };
        let get = |id: &str| self.items.get(id).and_then(Entry::item);
        let deps: Vec<Value> = it
            .blocked_by
            .iter()
            .filter_map(|id| get(id))
            .map(brief)
            .collect();
        let siblings: Vec<Value> = idx
            .children_of(it.parent.as_deref().unwrap_or(&root))
            .iter()
            .filter_map(|id| get(id))
            .filter(|x| {
                x.id != it.id && ["done", "toReview", "accepted"].contains(&x.status.as_str())
            })
            .map(brief)
            .collect();
        let children: Vec<Value> = idx
            .children_of(&it.id)
            .iter()
            .filter_map(|id| get(id))
            .map(brief)
            .collect();
        let ancestors: Vec<Value> = model::ancestors(&self.items, &it.id, &root)
            .iter()
            .rev()
            .filter_map(|id| get(id))
            .map(brief)
            .collect();
        let mut m = it.public();
        m.insert(
            "number".into(),
            json!(idx.numbers.get(&it.id).cloned().unwrap_or_default()),
        );
        m.insert(
            "blocked".into(),
            json!(model::blockers(&self.items, it, self.deps_need())),
        );
        m.insert("dependencies".into(), Value::Array(deps));
        m.insert("siblings".into(), Value::Array(siblings));
        m.insert("children".into(), Value::Array(children));
        m.insert("ancestors".into(), Value::Array(ancestors));
        let question = self
            .runtime_item(&it.id)
            .and_then(|r| r.get("question"))
            .filter(|q| truthy(q))
            .cloned()
            .unwrap_or(Value::Null);
        m.insert("question".into(), question);
        m.insert("log".into(), Value::Array(self.read_log(&it.id)));
        Value::Object(m)
    }

    /// The last lines of an item's log; a line that is not JSON is left out.
    fn read_log(&self, id: &str) -> Vec<Value> {
        self.read_log_last(id, LOG_LINES)
    }

    /// The last `n` lines of an item's log (v2's `readLog`); a line that is not JSON is left out.
    pub(crate) fn read_log_last(&self, id: &str, n: usize) -> Vec<Value> {
        let Ok(bytes) = plain::read(&self.dir.join("items").join(format!("{id}.log.jsonl"))) else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.split('\n').filter(|l| !l.is_empty()).collect();
        lines[lines.len().saturating_sub(n)..]
            .iter()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| !v.is_null())
            .collect()
    }
}

/// Only the Faustian app (`ui`) gives `folders`: anyone else who does is refused.
pub fn only_the_app_gives_folders(
    op: &str,
    args: &Map<String, Value>,
    ui: bool,
) -> Result<(), HubError> {
    if !ui && args.get("folders").is_some_and(|f| !f.is_null()) {
        let mut e = HubError::new(
            ErrorCode::Refused,
            format!("{op}: only the Faustian app gives folders to look in"),
        );
        e.detail = json!({"code": "folders_ui_only", "args": {}})
            .as_object()
            .cloned();
        return Err(e);
    }
    Ok(())
}

/// The `folders` a call gives (none when it gives none).
pub fn folders_of(args: &Map<String, Value>) -> Vec<String> {
    match args.get("folders") {
        Some(Value::Array(l)) => l
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    }
}

/// The projects' limits from the limit registry ([`crate::limits::projects`]), read by the hub
/// each time an op uses one: the items one call of an agent's team tools may make or change
/// ([`agent`]), the items one chat's agent may make, the draft versions kept ([`plan`]) and the
/// characters of an item's agent's first message ([`prompt`]). Its default is v2's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub per_call: usize,
    pub per_chat: usize,
    pub versions: usize,
    pub context: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            per_call: agent::MAX_PER_CALL,
            per_chat: agent::MAX_PER_CHAT,
            versions: plan::MAX_VERSIONS,
            context: prompt::LIMIT,
        }
    }
}

/// How many times each project changed as the hub saw it (`seq` of `project.snapshot`), counted as
/// v2 counts it: 1 when first read, one more each time its items are found changed by someone
/// else (a hand edit, another program), and one more for each op that wrote them. Kept while
/// the hub runs.
#[derive(Default)]
pub struct Seqs(std::sync::Mutex<std::collections::HashMap<String, (u64, u64)>>);

impl Seqs {
    /// The projects as read now: each whose items are not as last seen counts once more.
    fn seen(&self, all: &Projects) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for p in &all.list {
            match m.get_mut(&p.id) {
                Some((texts, seq)) if *texts != p.texts => {
                    *texts = p.texts;
                    *seq += 1;
                }
                Some(_) => {}
                None => {
                    m.insert(p.id.clone(), (p.texts, 1));
                }
            }
        }
    }

    /// Project `id` written by an op that did not change its items as last seen.
    fn wrote(&self, id: &str) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, seq)) = m.get_mut(id) {
            *seq += 1;
        }
    }

    fn of(&self, id: &str) -> u64 {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.get(id).map_or(1, |(_, seq)| *seq)
    }
}

/// Answers one of [`OPS`]. `home` is the user's home (projects are under `~/.faustian/projects`);
/// `ui`: the call came from the Faustian app, the only one that may give `folders`.
/// A snapshot's `seq` is 1: [`call_seen`] counts the changes.
pub fn call(
    op: &str,
    args: &Map<String, Value>,
    home: Option<&Path>,
    ui: bool,
) -> Result<Value, HubError> {
    call_seen(op, args, home, ui, &Seqs::default(), Limits::default())
}

/// [`call`], the changes counted in `seqs` (the hub's, as long as it runs), within `limits`
/// (the registry's now).
pub fn call_seen(
    op: &str,
    args: &Map<String, Value>,
    home: Option<&Path>,
    ui: bool,
    seqs: &Seqs,
    limits: Limits,
) -> Result<Value, HubError> {
    only_the_app_gives_folders(op, args, ui)?;
    // Items, projects and plans are made, changed and deleted by the app only on this link (a
    // chat's agent makes and changes items with its team tools, [`agent`]):
    // `item_edit_ui_only`, `item_move_ui_only`, `items_update_ui_only`, `items_create_ui_only`,
    // `item_delete_ui_only`, `project_create_ui_only`, `plan_accept_ui_only`,
    // `plan_discard_ui_only`, `plan_versions_ui_only`, `plan_saveVersion_ui_only`,
    // `plan_dropVersion_ui_only` (v2: "not allowed: only the user ...").
    // Deleting a project is the user's for good, in v2's words (`project_delete_ui_only`).
    if !ui && remove::OPS.contains(&op) {
        let mut e = HubError::new(
            ErrorCode::Refused,
            "not allowed: only the user deletes projects",
        );
        e.detail = json!({"code": "project_delete_ui_only", "args": {}})
            .as_object()
            .cloned();
        return Err(e);
    }
    // Committing is the user's, in v2's words (`project_commit_ui_only`).
    if !ui && commit::OPS.contains(&op) {
        let mut e = HubError::new(ErrorCode::Refused, "not allowed: only the user commits");
        e.detail = json!({"code": "project_commit_ui_only", "args": {}})
            .as_object()
            .cloned();
        return Err(e);
    }
    // Taking one off the list is the user's too, in v2's words (`project_forget_ui_only`).
    if !ui && forget::OPS.contains(&op) {
        let mut e = HubError::new(
            ErrorCode::Refused,
            "not allowed: only the user removes projects from the list",
        );
        e.detail = json!({"code": "project_forget_ui_only", "args": {}})
            .as_object()
            .cloned();
        return Err(e);
    }
    if !ui
        && (edit::OPS.contains(&op)
            || create::OPS.contains(&op)
            || make::OPS.contains(&op)
            || plan::OPS.contains(&op))
    {
        let mut e = HubError::new(
            ErrorCode::Refused,
            format!("{op}: only the Faustian app changes work items for now"),
        );
        e.detail = json!({"code": format!("{}_ui_only", op.replace('.', "_")), "args": {}})
            .as_object()
            .cloned();
        return Err(e);
    }
    let all = Projects::discover(home, &folders_of(args));
    seqs.seen(&all);
    let s = |k: &str| args.get(k).and_then(Value::as_str);
    if make::OPS.contains(&op) {
        // Made: first read, and once more for its own write, as v2 counts it (`seq` 2); brought
        // back: read again only (1).
        let mut r = make::call(home, args)?;
        seqs.seen(&Projects::discover(home, &folders_of(args)));
        let id = r["id"].as_str().unwrap_or_default().to_string();
        if r.get("restored").is_none() {
            seqs.wrote(&id);
        }
        r["seq"] = json!(seqs.of(&id));
        return Ok(r);
    }
    if commit::OPS.contains(&op) {
        return commit::call(home, args);
    }
    if remove::OPS.contains(&op) || forget::OPS.contains(&op) {
        let r = if forget::OPS.contains(&op) {
            forget::call(home, args)?
        } else {
            remove::call(home, args)?
        };
        seqs.seen(&Projects::discover(home, &folders_of(args)));
        return Ok(r);
    }
    let writes = write::OPS.contains(&op)
        || edit::OPS.contains(&op)
        || create::OPS.contains(&op)
        || plan::OPS.contains(&op);
    if writes {
        let r = answer(&all, op, args, limits);
        // Written: read again, so the op counts once and its own writes are not found later
        // as someone else's.
        if r.is_ok() {
            let id = all.project_for_item(args).map(|p| p.id.clone()).ok();
            let before = id.as_deref().map(|i| seqs.of(i));
            seqs.seen(&Projects::discover(home, &folders_of(args)));
            // v2 saves the runtime file on a discard, so it counts even with no draft gone.
            if let (Some(id), "plan.discard") = (&id, op)
                && before == Some(seqs.of(id))
            {
                seqs.wrote(id);
            }
        }
        return r;
    }
    match op {
        "project.snapshot" => {
            let p = all.project_of(s("project"))?;
            let mut snap = p.snapshot();
            snap["seq"] = json!(seqs.of(&p.id));
            Ok(snap)
        }
        _ => answer(&all, op, args, limits),
    }
}

/// One of [`OPS`] on the projects as read.
fn answer(
    all: &Projects,
    op: &str,
    args: &Map<String, Value>,
    limits: Limits,
) -> Result<Value, HubError> {
    let s = |k: &str| args.get(k).and_then(Value::as_str);
    match op {
        "project.list" => Ok(Value::Array(
            all.list.iter().map(Project::summary).collect(),
        )),
        "project.snapshot" => Ok(all.project_of(s("project"))?.snapshot()),
        "project.overview" => {
            let p = all.project_for_item(args)?;
            let from = match s("item") {
                Some(i) => Some(p.item_of(Some(i))?),
                None => None,
            };
            let depth = args.get("depth").and_then(Value::as_u64).unwrap_or(10);
            Ok(p.overview(from, depth))
        }
        "item.get" => {
            let p = all.project_for_item(args)?;
            Ok(p.detail(p.item_of(s("item"))?))
        }
        op if write::OPS.contains(&op) => write::call(all, op, args),
        op if edit::OPS.contains(&op) => edit::call(all, op, args),
        op if create::OPS.contains(&op) => create::call(all, op, args),
        op if plan::OPS.contains(&op) => plan::call(all, op, args, limits.versions),
        other => Err(HubError::new(
            ErrorCode::UnknownOp,
            format!("unknown operation: {other}"),
        )),
    }
}

#[cfg(all(test, windows))]
mod windows_paths {
    use super::*;

    /// A folder read with `canonicalize` (`\\?\C:\…`, `\\?\UNC\host\…`) is the folder given as
    /// v2 says it (`C:\…`, `\\host\…`): one project, found either way; a `/` in it is a `\`.
    #[test]
    fn a_folder_read_with_its_verbatim_prefix_is_the_same_project() {
        assert_eq!(
            resolve(Path::new(r"\\?\C:\Users\me\repo/old")),
            PathBuf::from(r"C:\Users\me\repo\old")
        );
        assert!(same_path(
            Path::new(r"\\?\C:\Users\me\repo"),
            Path::new(r"C:\Users\Me\repo")
        ));
        assert!(same_path(
            Path::new(r"\\?\UNC\host\share\repo"),
            Path::new(r"\\host\share\repo")
        ));
        assert!(!same_path(
            Path::new(r"\\?\C:\Users\me\repo"),
            Path::new(r"C:\Users\me\other")
        ));
    }
}
