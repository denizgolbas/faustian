//! A planner's drafts, as v2's `plan.accept`, `plan.discard` and the draft versions do them.
//!
//! `plan.accept` turns every draft under an item into todo; `plan.discard` deletes each, its log
//! and its runtime entry, and moves an item under one that is not a draft up out of it first
//! (v3's rule: the user's work is not deleted with a draft). Each logs once on the item: `plan
//! accepted` or `plan discarded`, with how many drafts. The versions (`plan.versions`,
//! `plan.saveVersion`, `plan.dropVersion`) are the draft under an item as it was after each of
//! the planner's turns, kept on this computer beside the runtime file (`plans/<item>.json`), at
//! most [`MAX_VERSIONS`] of them.

use super::edit::{size_word, text};
use super::frontmatter::js_trim;
use super::model::{self, Entry};
use super::write::{self, append_log, bad, failed, now_iso, replace, set_fields};
use super::{Project, Projects, plain, start};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::Path;

/// The ops this module answers.
pub const OPS: [&str; 5] = [
    "plan.accept",
    "plan.discard",
    "plan.versions",
    "plan.saveVersion",
    "plan.dropVersion",
];

/// How many draft versions of an item are kept (v2's `MAX_VERSIONS`).
pub const MAX_VERSIONS: usize = 30;

/// `id` and everything under it, each before its children, in their order (v2's `subtree`).
fn subtree(p: &Project, id: &str) -> Vec<String> {
    let idx = model::index(&p.items, &p.root_id());
    let mut out = Vec::new();
    let mut walk = vec![id.to_string()];
    while let Some(x) = walk.pop() {
        walk.extend(idx.children_of(&x).iter().rev().cloned());
        out.push(x);
    }
    out
}

/// The drafts under `id`, not `id` itself.
fn drafts(p: &Project, id: &str) -> Vec<String> {
    subtree(p, id)
        .into_iter()
        .filter(|x| x != id && matches!(p.items.get(x), Some(Entry::Item(i)) if i.draft))
        .collect()
}

fn log_on(p: &Project, id: &str, kind: &str, count: usize) -> Result<(), HubError> {
    let mut entry = Map::new();
    entry.insert("by".into(), json!("user"));
    entry.insert("kind".into(), json!(kind));
    entry.insert("items".into(), json!(count));
    append_log(&p.dir, id, entry)
}

/// Each draft: no longer a draft, todo, written as v2's `writeItem` writes it (`updated`, the
/// next `rev`); nothing else in its file changes.
fn accept(p: &Project, id: &str) -> Result<Value, HubError> {
    let drafts = drafts(p, id);
    for d in &drafts {
        write::writable(p, d)?;
    }
    for d in &drafts {
        let file = p.dir.join("items").join(format!("{d}.md"));
        let old = plain::read(&file).map_err(|e| failed(format!("the item's file: {e}")))?;
        let Ok(text_now) = std::str::from_utf8(&old) else {
            return Err(failed("the item's file is not UTF-8; it is not written"));
        };
        let rev = match model::read_item(text_now, d, "", "") {
            Entry::Item(i) => i.rev,
            Entry::Error { error, .. } => {
                return Err(failed(format!(
                    "the file of item {d} cannot be read ({error}); fix it by hand"
                )));
            }
        };
        let new = set_fields(
            text_now,
            &[
                ("status", json!("todo")),
                ("draft", Value::Null),
                ("updated", json!(now_iso())),
                ("rev", json!(rev + 1)),
            ],
        )?;
        replace(&file, Some(&old), &new)?;
    }
    log_on(p, id, "plan accepted", drafts.len())?;
    Ok(json!({"items": drafts.len()}))
}

/// The items under `id` that are not drafts but sit under one that goes (`gone`), each with the
/// nearest parent above it that stays: where it moves up to, with everything under it.
fn kept_under(p: &Project, id: &str, gone: &[String]) -> Vec<(String, String)> {
    let parent_of = |x: &str| match p.items.get(x) {
        Some(Entry::Item(i)) => i.parent.clone(),
        _ => None,
    };
    subtree(p, id)
        .into_iter()
        .filter(|x| !gone.contains(x))
        .filter(|x| parent_of(x).is_some_and(|up| gone.contains(&up)))
        .filter_map(|x| {
            let mut up = parent_of(&x)?;
            while gone.contains(&up) {
                up = parent_of(&up)?;
            }
            Some((x, up))
        })
        .collect()
}

/// `p` with its items as their files say now.
fn read_again(p: &Project) -> Project {
    let (items, texts) = super::read_items(&p.dir.join("items"));
    Project {
        id: p.id.clone(),
        dir: p.dir.clone(),
        folder: p.folder.clone(),
        personal: p.personal,
        config: p.config.clone(),
        runtime: p.runtime.clone(),
        items,
        texts,
    }
}

/// The drafts under `id` go: each one's file, its log, its runtime entry. v3's own rule (the
/// coordinator's, 28 Dec): the user's work is not deleted with a draft, where v2 took a draft's
/// whole subtree. An item that is not a draft but sits under one that goes moves up first, with
/// everything under it, to the nearest parent that stays, at the end of that one's children, as
/// `item.move` puts it (its log says `move`, from and to).
pub(super) fn discard(all: &Projects, p: &Project, id: &str) -> Result<Value, HubError> {
    let drafts = drafts(p, id);
    let kept = kept_under(p, id, &drafts);
    for x in drafts.iter().chain(kept.iter().map(|(x, _)| x)) {
        write::writable(p, x)?;
    }
    for (x, up) in &kept {
        let mut args = Map::new();
        args.insert("item".into(), json!(x));
        args.insert("parent".into(), json!(up));
        super::edit::move_item(&read_again(p), &args)?;
    }
    let items = p.dir.join("items");
    for x in &drafts {
        for f in [format!("{x}.md"), format!("{x}.log.jsonl")] {
            match std::fs::remove_file(items.join(&f)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(failed(format!("{f} could not be deleted: {e}")));
                }
                _ => {}
            }
        }
    }
    start::forget_items(
        &all.base.join(&p.id).join("runtime.json"),
        &p.folder,
        &drafts,
    )?;
    log_on(p, id, "plan discarded", drafts.len())?;
    Ok(json!({"items": drafts.len()}))
}

/// A list of strings as v2 keeps it: each trimmed, empty ones left out, at most `most`.
fn words(v: Option<&Value>, max: usize, most: usize) -> Value {
    let list = v
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    Value::Array(
        list.iter()
            .map(|x| js_trim(&text(Some(x), max)).to_string())
            .filter(|x| !x.is_empty())
            .take(most)
            .map(Value::String)
            .collect(),
    )
}

/// A version's items as v2's `versionItems` keeps them: at most 200 a level, six levels deep.
fn version_items(list: Option<&Value>, depth: usize) -> Result<Value, HubError> {
    let Some(list) = list.and_then(Value::as_array) else {
        return Err(bad("items must be a list"));
    };
    if depth > 6 {
        return Err(bad("a version is at most six levels deep"));
    }
    let mut out = Vec::new();
    for x in list.iter().take(200) {
        let Some(o) = x.as_object() else {
            return Err(bad("every item must be an object"));
        };
        let children = match o.get("children") {
            Some(c @ Value::Array(_)) => version_items(Some(c), depth + 1)?,
            _ => version_items(Some(&json!([])), depth + 1)?,
        };
        out.push(json!({
            "key": text(o.get("key"), 64),
            "title": js_trim(&text(o.get("title"), 200)),
            "description": text(o.get("description"), 4000),
            "size": size_word(o.get("size")),
            "criteria": words(o.get("criteria"), 1000, 50),
            "after": words(o.get("after"), 200, 20),
            "children": children,
        }));
    }
    Ok(Value::Array(out))
}

/// The versions kept for an item: what the file has that is a version, the last `kept`
/// ([`MAX_VERSIONS`] unless the registry says otherwise).
fn read_versions(bytes: Option<&[u8]>, kept: usize) -> Vec<Value> {
    let list = bytes
        .and_then(|b| serde_json::from_slice::<Value>(b).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let list: Vec<Value> = list
        .into_iter()
        .filter(|v| v.is_object() && v["items"].is_array())
        .collect();
    let skip = list.len().saturating_sub(kept);
    list.into_iter().skip(skip).collect()
}

/// Writes the versions as v2 does (one line of JSON), the folder and the file the user's only.
fn save_versions(file: &Path, old: Option<&[u8]>, versions: &[Value]) -> Result<(), HubError> {
    if let Some(dir) = file.parent() {
        faustian_hub_life::paths::ensure_private_dir(dir)
            .map_err(|e| failed(format!("the plans folder: {e}")))?;
    }
    let text = serde_json::to_string(versions).unwrap_or_default();
    replace(file, old, &text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn versions(
    all: &Projects,
    p: &Project,
    op: &str,
    id: &str,
    args: &Map<String, Value>,
    kept: usize,
) -> Result<Value, HubError> {
    let file = all
        .base
        .join(&p.id)
        .join("plans")
        .join(format!("{id}.json"));
    let old = plain::read(&file).ok();
    let mut versions = read_versions(old.as_deref(), kept);
    match op {
        "plan.saveVersion" => {
            let items = version_items(args.get("items"), 0)?;
            if versions.last().is_none_or(|l| l["items"] != items) {
                versions.push(json!({"at": now_iso(), "items": items}));
                let over = versions.len().saturating_sub(kept);
                versions.drain(..over);
                save_versions(&file, old.as_deref(), &versions)?;
            }
        }
        "plan.dropVersion" if !versions.is_empty() => {
            versions.pop();
            save_versions(&file, old.as_deref(), &versions)?;
        }
        _ => {}
    }
    Ok(json!({"versions": versions}))
}

/// Answers one of [`OPS`], keeping `kept` draft versions of an item.
pub fn call(
    all: &Projects,
    op: &str,
    args: &Map<String, Value>,
    kept: usize,
) -> Result<Value, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let p = all.project_for_item(args)?;
    let id = p
        .item_of(args.get("item").and_then(Value::as_str))?
        .id
        .clone();
    match op {
        "plan.accept" => accept(p, &id),
        "plan.discard" => discard(all, p, &id),
        _ => versions(all, p, op, &id, args, kept),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v2's `versionItems`: its refusals, and each field as it keeps it.
    #[test]
    fn a_version_is_kept_as_v2_keeps_it() {
        for (items, want) in [
            (json!("x"), "items must be a list"),
            (json!([5]), "every item must be an object"),
            (
                (0..8).fold(
                    json!([{"title": "leaf"}]),
                    |c, _| json!([{"title": "t", "children": c}]),
                ),
                "a version is at most six levels deep",
            ),
        ] {
            let got = version_items(Some(&items), 0).map_err(|e| e.message);
            assert_eq!(got, Err(want.to_string()), "{items}");
        }
        let kept = version_items(
            Some(&json!([{
                "key": "k".repeat(70),
                "title": "  T  ",
                "size": " m ",
                "criteria": [" c ", "", 3, null],
                "after": [" a1 "],
                "children": "no",
            }])),
            0,
        )
        .unwrap();
        assert_eq!(
            kept,
            json!([{
                "key": "k".repeat(64),
                "title": "T",
                "description": "",
                "size": "M",
                "criteria": ["c"],
                "after": ["a1"],
                "children": [],
            }])
        );
    }

    /// v3's, not v2's: an item that is no draft under a draft that goes moves to the nearest
    /// parent that stays (not to the goal), even one that moves itself; what is under it goes with
    /// it, not on its own.
    #[test]
    fn an_item_under_drafts_moves_to_the_nearest_parent_that_stays() {
        let dir = tempfile::tempdir().unwrap();
        let files = dir.path().join("items");
        std::fs::create_dir_all(&files).unwrap();
        for (id, parent, draft) in [
            ("g0", "", false),
            ("m0", "g0", false),
            ("d1", "m0", true),
            ("d2", "d1", true),
            ("k1", "d2", false),
            ("k2", "k1", false),
            ("m2", "d1", false),
            ("d3", "m2", true),
            ("k4", "d3", false),
            ("n1", "g0", false),
        ] {
            let parent = if parent.is_empty() {
                String::new()
            } else {
                format!("parent: {parent}\n")
            };
            let text = format!(
                "---\nid: {id}\n{parent}order: \"{id}\"\ntitle: {id}\nstatus: todo\ndraft: {draft}\n---\n"
            );
            std::fs::write(files.join(format!("{id}.md")), text).unwrap();
        }
        let (items, texts) = super::super::read_items(&files);
        let p = Project {
            id: "p".into(),
            dir: dir.path().into(),
            folder: dir.path().into(),
            personal: false,
            config: Map::new(),
            runtime: Map::new(),
            items,
            texts,
        };
        let gone = drafts(&p, "g0");
        assert_eq!(gone, ["d1", "d2", "d3"]);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            kept_under(&p, "g0", &gone),
            [pair("k1", "m0"), pair("m2", "m0"), pair("k4", "m2")]
        );
    }

    /// The file's versions: only what is one, the last thirty.
    #[test]
    fn only_versions_are_read_and_the_last_thirty() {
        let many: Vec<Value> = (0..35).map(|i| json!({"at": i, "items": []})).collect();
        let mut text = serde_json::to_vec(&many).unwrap();
        let got = read_versions(Some(&text), MAX_VERSIONS);
        assert_eq!(got.len(), 30);
        assert_eq!(got[0]["at"], 5);
        text = br#"[{"items": 1}, 4, {"at": 1, "items": []}]"#.to_vec();
        assert_eq!(
            read_versions(Some(&text), MAX_VERSIONS),
            vec![json!({"at": 1, "items": []})]
        );
        assert!(read_versions(Some(b"{}"), MAX_VERSIONS).is_empty());
        assert!(read_versions(None, MAX_VERSIONS).is_empty());
    }
}
