//! Editing a work item (`item.edit`, dvvkc0), as v2's projects service does (`edit`): its title,
//! description, acceptance criteria, result, dependencies, flags, pull request and size, with
//! `expectRev` refusing a stale edit (CONFLICT, the item as it is now). Written as
//! [`super::write`] writes: in place, only the lines that change and the body when one of its
//! parts does, the file's line endings kept, whole or not at all, only when it is on disk as it
//! was read, nothing through a link; a file that cannot be read is never written. The log gets
//! `{kind: edit, fields}`.
//!
//! Moving an item (`item.move`) and a list of changes (`items.update`) are v2's too, written the
//! same way, each item it changes logged.
//!
//! The Faustian app's only (`item_edit_ui_only`, `item_move_ui_only`, `items_update_ui_only` to
//! any other connection, refused in [`super::call`]), but for `items.update` from a chat's agent
//! ([`super::agent`]): each change as [`model::may`] lets it (a worker's criteria for its own item
//! only proposed, in its log), the whole list checked before any of it is written.

use super::agent::Who;
use super::model::{self, Entry, Item, Items};
use super::write::{self, bad_coded, conflict, failed};
use super::{Project, Projects, frontmatter, plain};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::PathBuf;

/// The ops this module answers.
pub const OPS: [&str; 3] = ["item.edit", "item.move", "items.update"];

/// v2's `str(v, max)`: a string argument cut to `max` UTF-16 units, as JavaScript counts them
/// (a pair split there is left out whole, where v2 would keep half of it); anything else is
/// empty.
pub fn text(v: Option<&Value>, max: usize) -> String {
    let Some(Value::String(s)) = v else {
        return String::new();
    };
    let mut units = 0;
    s.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= max
        })
        .collect()
}

/// v2's `String(v)` of a list's part: a string as it is, a number as JavaScript writes it,
/// nothing for `null`.
fn js_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// v2's `String(v || '')`: nothing for a value JavaScript counts as false.
fn js_string_or_empty(v: &Value) -> String {
    if super::truthy(v) {
        js_string(v)
    } else {
        String::new()
    }
}

/// v2's `flagWord`: lower case, a run of anything but letters, digits and `-` one `-`, no `-` at
/// either end, at most 40 characters.
pub fn flag_word(v: &Value) -> String {
    let s = js_string_or_empty(v);
    let lower = frontmatter::js_trim(&s).to_lowercase();
    let mut out = String::new();
    let mut run = false;
    for c in lower.chars() {
        if c.is_alphanumeric() || c == '-' {
            out.push(c);
            run = false;
        } else if !run {
            out.push('-');
            run = true;
        }
    }
    out.trim_matches('-').chars().take(40).collect()
}

/// v2's `sizeWord`: S, M or L, else none.
pub fn size_word(v: Option<&Value>) -> String {
    let s = v.map(js_string_or_empty).unwrap_or_default();
    let up = frontmatter::js_trim(&s).to_uppercase();
    if ["S", "M", "L"].contains(&up.as_str()) {
        up
    } else {
        String::new()
    }
}

/// v2's criteria from a call: text, or `{text, done}`; at most 1000 characters each, the empty
/// ones left out, at most 50.
fn criteria(v: Option<&Value>) -> Vec<(String, bool)> {
    let Some(Value::Array(list)) = v else {
        return Vec::new();
    };
    list.iter()
        .map(|c| match c {
            Value::Object(o) => (
                frontmatter::js_trim(&text(o.get("text"), 1000)).to_string(),
                o.get("done").is_some_and(super::truthy),
            ),
            other => (
                frontmatter::js_trim(&text(Some(other), 1000)).to_string(),
                false,
            ),
        })
        .filter(|(t, _)| !t.is_empty())
        .take(50)
        .collect()
}

/// The fields an edit changes, in v2's order, and what the item becomes.
struct Changed {
    item: Item,
    fields: Vec<&'static str>,
    lines: Vec<(&'static str, Value)>,
    body: bool,
}

/// What `args` changes of `now` (v2's `edit`), or why not.
fn changes(p: &super::Project, now: &Item, args: &Map<String, Value>) -> Result<Changed, HubError> {
    let mut c = Changed {
        item: now.clone(),
        fields: Vec::new(),
        lines: Vec::new(),
        body: false,
    };
    if args.contains_key("title") {
        let t = frontmatter::js_trim(&text(args.get("title"), 200)).to_string();
        if t.is_empty() {
            return Err(bad_coded(
                "item_title_needed",
                json!({}),
                "a title is needed",
            ));
        }
        c.lines.push(("title", json!(t)));
        c.item.title = t;
        c.fields.push("title");
    }
    if args.contains_key("description") {
        c.item.body.description = text(args.get("description"), 50000);
        c.body = true;
        c.fields.push("description");
    }
    if args.contains_key("criteria") {
        c.item.body.criteria = criteria(args.get("criteria"));
        c.body = true;
        c.fields.push("criteria");
    }
    if args.contains_key("result") {
        c.item.body.result = text(args.get("result"), 50000);
        c.body = true;
        c.fields.push("result");
    }
    if args.contains_key("blockedBy") {
        let refs = match args.get("blockedBy") {
            Some(Value::Array(l)) => l.clone(),
            _ => Vec::new(),
        };
        let mut ids: Vec<String> = Vec::new();
        for r in &refs {
            let id = p.item_of(Some(&js_string(r)))?.id.clone();
            ids.push(id);
        }
        if ids.contains(&now.id) {
            return Err(bad_coded(
                "item_waits_for_itself",
                json!({}),
                "an item cannot wait for itself",
            ));
        }
        if model::makes_cycle(&p.items, &now.id, &ids) {
            return Err(bad_coded(
                "item_dependency_cycle",
                json!({}),
                "these dependencies would make a cycle",
            ));
        }
        let mut seen = std::collections::HashSet::new();
        ids.retain(|i| seen.insert(i.clone()));
        c.lines.push(("blockedBy", json!(ids)));
        c.item.blocked_by = ids;
        c.fields.push("blockedBy");
    }
    if args.contains_key("flags") {
        let flags: Vec<String> = match args.get("flags") {
            Some(Value::Array(l)) => l
                .iter()
                .map(flag_word)
                .filter(|f| !f.is_empty())
                .take(20)
                .collect(),
            _ => Vec::new(),
        };
        c.lines.push(("flags", json!(flags)));
        c.item.flags = flags;
        c.fields.push("flags");
    }
    if args.contains_key("pr") {
        let pr = frontmatter::js_trim(&text(args.get("pr"), 500)).to_string();
        c.lines.push((
            "pr",
            if pr.is_empty() {
                Value::Null
            } else {
                json!(pr)
            },
        ));
        c.item.pr = pr;
        c.fields.push("pr");
    }
    if args.contains_key("size") {
        let size = size_word(args.get("size"));
        c.lines.push((
            "size",
            if size.is_empty() {
                Value::Null
            } else {
                json!(size)
            },
        ));
        c.item.size = size;
        c.fields.push("size");
    }
    Ok(c)
}

/// v2's `brief` of an item, numbered as `items` has it.
fn brief_in(p: &Project, items: &Items, it: &Item) -> Value {
    let idx = model::index(items, &p.root_id());
    let mut m = Map::new();
    m.insert("project".into(), json!(p.id));
    m.insert("id".into(), json!(it.id));
    m.insert(
        "number".into(),
        json!(idx.numbers.get(&it.id).cloned().unwrap_or_default()),
    );
    m.insert("title".into(), json!(it.title));
    m.insert("status".into(), json!(it.status));
    m.insert("flags".into(), json!(it.flags));
    m.insert("rev".into(), json!(it.rev));
    if it.draft {
        m.insert("draft".into(), json!(true));
    }
    Value::Object(m)
}

/// An item's file as it is on disk now, not as the call began: its path, bytes and what it says.
/// One that cannot be read is refused, and so never written over.
pub(super) struct Now {
    file: PathBuf,
    old: Vec<u8>,
    pub(super) item: Item,
}

pub(super) fn read_now(p: &Project, id: &str) -> Result<Now, HubError> {
    write::writable(p, id)?;
    let file = p.dir.join("items").join(format!("{id}.md"));
    let old = plain::read(&file).map_err(|e| failed(format!("the item's file: {e}")))?;
    let Ok(text) = std::str::from_utf8(&old) else {
        return Err(failed("the item's file is not UTF-8; it is not written"));
    };
    match model::read_item(text, id, "", "") {
        Entry::Item(item) => Ok(Now {
            item: *item,
            file,
            old,
        }),
        Entry::Error { error, .. } => Err(failed(format!(
            "the file of item {id} cannot be read ({error}); fix it by hand"
        ))),
    }
}

impl Now {
    /// The item's file as it was read.
    pub(super) fn text(&self) -> &str {
        std::str::from_utf8(&self.old).expect("read as UTF-8")
    }

    /// Writes `lines`, then `updated` and the next revision, and the body as `body` says when
    /// given; what the item says then.
    pub(super) fn write(
        self,
        mut lines: Vec<(&str, Value)>,
        body: Option<&frontmatter::Body>,
    ) -> Result<Item, HubError> {
        let text = std::str::from_utf8(&self.old).expect("read as UTF-8");
        let mut item = self.item;
        item.rev += 1;
        lines.push(("updated", json!(write::now_iso())));
        lines.push(("rev", json!(item.rev)));
        let mut new = write::set_fields(text, &lines)?;
        if let Some(b) = body {
            new = write::set_body(&new, b)?;
            item.body = b.clone();
        }
        write::replace(&self.file, Some(&self.old), &new)?;
        Ok(item)
    }
}

fn log(p: &Project, id: &str, kind: &str, more: Map<String, Value>) -> Result<(), HubError> {
    log_by(p, id, "user", kind, more)
}

fn log_by(
    p: &Project,
    id: &str,
    by: &str,
    kind: &str,
    more: Map<String, Value>,
) -> Result<(), HubError> {
    let mut entry = Map::new();
    entry.insert("by".into(), json!(by));
    entry.insert("kind".into(), json!(kind));
    entry.extend(more);
    write::append_log(&p.dir, id, entry)
}

fn edit(p: &Project, args: &Map<String, Value>) -> Result<Value, HubError> {
    let it = p.item_of(args.get("item").and_then(Value::as_str))?;
    let now = read_now(p, &it.id)?;
    if let Some(want) = args.get("expectRev").and_then(Value::as_i64)
        && want != now.item.rev
    {
        let mut e = conflict(format!(
            "changed meanwhile (revision {}, not {want}); here is the current text",
            now.item.rev
        ));
        e.detail = json!({"current": p.detail(&now.item)}).as_object().cloned();
        return Err(e);
    }
    let c = changes(p, &now.item, args)?;
    if c.fields.is_empty() {
        return Ok(brief_in(p, &p.items, &now.item));
    }
    let mut item = now.write(c.lines, c.body.then_some(&c.item.body))?;
    item = Item {
        rev: item.rev,
        ..c.item
    };
    let mut more = Map::new();
    more.insert("fields".into(), json!(c.fields));
    log(p, &item.id, "edit", more)?;
    Ok(brief_in(p, &p.items, &item))
}

/// v2's `move`: under `parent` (its own by default), before or after a sibling there (the end by
/// default), never under itself. Its order key goes between its new neighbours'; when there is no
/// room between them (keys written by hand), the siblings are numbered again (v2's `spread`), and
/// each whose key changes is written too.
pub(super) fn move_item(p: &Project, args: &Map<String, Value>) -> Result<Value, HubError> {
    let root = p.root_id();
    let it = p.item_of(args.get("item").and_then(Value::as_str))?;
    if it.id == root {
        return Err(bad_coded(
            "item_goal_kept",
            json!({}),
            "the project's goal cannot be moved",
        ));
    }
    let named = |k: &str| args.get(k).filter(|v| super::truthy(v)).map(js_string);
    let parent = match named("parent") {
        Some(r) => p.item_of(Some(&r))?.id.clone(),
        None => match &it.parent {
            Some(id) if p.items.contains_key(id) => id.clone(),
            _ => root.clone(),
        },
    };
    if parent == it.id || model::ancestors(&p.items, &parent, &root).contains(&it.id) {
        return Err(bad_coded(
            "item_under_itself",
            json!({}),
            "an item cannot move under itself",
        ));
    }
    let idx = model::index(&p.items, &root);
    let siblings: Vec<&Item> = idx
        .children_of(&parent)
        .iter()
        .filter(|id| **id != it.id)
        .filter_map(|id| p.items.get(id).and_then(Entry::item))
        .collect();
    let place = |r: String| -> Result<Option<usize>, HubError> {
        let x = p.item_of(Some(&r))?;
        Ok(siblings.iter().position(|s| s.id == x.id))
    };
    let at = if let Some(b) = named("before") {
        place(b)?.ok_or_else(|| not_sibling("before"))?
    } else if let Some(a) = named("after") {
        place(a)?.ok_or_else(|| not_sibling("after"))? + 1
    } else {
        siblings.len()
    };
    let lo = if at > 0 {
        siblings[at - 1].order.as_str()
    } else {
        ""
    };
    let hi = siblings.get(at).map_or("", |s| s.order.as_str());
    // Its file first: one that cannot be read stops the move before any sibling is written.
    let now = read_now(p, &it.id)?;
    let mut items = p.items.clone();
    let order = match model::between(lo, hi) {
        Some(o) => o,
        None => {
            // No room between these keys (written by hand): the siblings are numbered again.
            let keys = model::spread(siblings.len() + 1);
            for (i, s) in siblings.iter().enumerate() {
                let key = &keys[if i < at { i } else { i + 1 }];
                if s.order != *key {
                    let x = read_now(p, &s.id)?.write(vec![("order", json!(key))], None)?;
                    let x = Item {
                        order: key.clone(),
                        ..x
                    };
                    items.insert(x.id.clone(), Entry::Item(Box::new(x)));
                }
            }
            keys[at].clone()
        }
    };
    let from = now.item.parent.clone();
    let mut lines = Vec::new();
    if from.as_deref() != Some(parent.as_str()) {
        lines.push(("parent", json!(parent)));
    }
    lines.push(("order", json!(order)));
    let moved = now.write(lines, None)?;
    let moved = Item {
        parent: Some(parent.clone()),
        order,
        ..moved
    };
    items.insert(moved.id.clone(), Entry::Item(Box::new(moved.clone())));
    let mut more = Map::new();
    more.insert("from".into(), json!(from));
    more.insert("to".into(), json!(parent));
    log(p, &moved.id, "move", more)?;
    Ok(brief_in(p, &items, &moved))
}

/// v2's refusal of a `before` or `after` that is no sibling under the new parent.
fn not_sibling(side: &str) -> HubError {
    bad_coded(
        "item_not_sibling",
        json!({"side": side}),
        format!("{side}: not a sibling there"),
    )
}

/// v2's `updateItems`: a list of changes, each to one item, each written (its revision counted)
/// and logged with the keys it gave. An empty title is no change. A change refused after others
/// were written leaves them written, as v2 does, and says which; but an agent's (`who`) list is
/// checked whole first, so that what it may not do writes nothing.
pub(super) fn update(
    p: &Project,
    args: &Map<String, Value>,
    who: Option<&Who>,
) -> Result<Value, HubError> {
    let Some(Value::Array(specs)) = args.get("items") else {
        return Err(bad_coded(
            "items_not_a_list",
            json!({}),
            "items must be a list",
        ));
    };
    if let Some(w) = who {
        check_each(p, specs, w)?;
    }
    let mut out = Vec::new();
    match update_each(p, specs, &mut out, who) {
        Ok(()) => Ok(json!({"items": out})),
        // v2 keeps what was written before a change it refuses: the refusal says which
        // (`written`, their briefs), for the page to say what was not.
        Err(mut e) if !out.is_empty() => {
            e.detail
                .get_or_insert_with(Map::new)
                .insert("written".into(), Value::Array(out));
            Err(e)
        }
        Err(e) => Err(e),
    }
}

/// The item a change names (v2's `itemOf`): an agent's own by default.
fn changed_item(
    at: &Project,
    spec: &Map<String, Value>,
    who: Option<&Who>,
) -> Result<String, HubError> {
    let named = spec.get("item").map(js_string).filter(|s| !s.is_empty());
    if named.is_none()
        && let Some(own) = who.and_then(|w| w.own_in(at))
    {
        return Ok(own.to_string());
    }
    Ok(at.item_of(named.as_deref())?.id.clone())
}

/// One change as an object, else v2's refusal.
fn change(spec: &Value) -> Result<&Map<String, Value>, HubError> {
    match spec {
        Value::Object(spec) => Ok(spec),
        _ => Err(bad_coded(
            "item_not_an_object",
            json!({}),
            "every change must be an object",
        )),
    }
}

/// What agent `w` may not do of a change to `it`, in v2's order (`updateItems`' `allow`s); and
/// whether its criteria are only proposed (its own item's, which it may not set).
fn judged(
    p: &Project,
    items: &Items,
    w: &Who,
    spec: &Map<String, Value>,
    it: &Item,
) -> Result<bool, HubError> {
    let no = |action: &str| w.refusal(p, items, action, Some(it));
    let has = |k: &str| spec.contains_key(k);
    let mut checks = Vec::new();
    if has("title") || has("description") {
        checks.push("edit");
    }
    if has("appendDescription") {
        checks.push(if w.planner() { "edit" } else { "editAppend" });
    }
    for action in checks {
        if let Some(e) = no(action) {
            return Err(e);
        }
    }
    let mut proposed = false;
    if has("criteria")
        && let Some(e) = no("criteria")
    {
        if w.own_in(p) == Some(it.id.as_str()) {
            proposed = true;
        } else {
            return Err(e);
        }
    }
    if has("flags")
        && let Some(e) = no("flags")
    {
        return Err(e);
    }
    if has("size")
        && let Some(e) = no("edit")
    {
        return Err(e);
    }
    Ok(proposed)
}

/// An agent's list of changes checked as [`update_each`] makes them, nothing written: each item
/// found (a title changed before it counts), readable, and each change one it may make.
fn check_each(p: &Project, specs: &[Value], w: &Who) -> Result<(), HubError> {
    let mut items = p.items.clone();
    for spec in specs {
        let spec = change(spec)?;
        let at = with_items(p, items.clone());
        let id = changed_item(&at, spec, Some(w))?;
        let mut it = read_now(p, &id)?.item;
        judged(p, &items, w, spec, &it)?;
        let t = frontmatter::js_trim(&text(spec.get("title"), 200)).to_string();
        if spec.contains_key("title") && !t.is_empty() {
            it.title = t;
        }
        items.insert(id, Entry::Item(Box::new(it)));
    }
    Ok(())
}

/// Each change of [`update`] in turn, its brief in `out` once written.
fn update_each(
    p: &Project,
    specs: &[Value],
    out: &mut Vec<Value>,
    who: Option<&Who>,
) -> Result<(), HubError> {
    let mut items = p.items.clone();
    for spec in specs {
        let spec = change(spec)?;
        let at = with_items(p, items.clone());
        let id = changed_item(&at, spec, who)?;
        let now = read_now(p, &id)?;
        let proposed = match who {
            Some(w) => judged(p, &items, w, spec, &now.item)?,
            None => false,
        };
        let mut it = now.item.clone();
        let mut lines: Vec<(&str, Value)> = Vec::new();
        let mut body = false;
        if spec.contains_key("title") {
            let t = frontmatter::js_trim(&text(spec.get("title"), 200)).to_string();
            if !t.is_empty() {
                lines.push(("title", json!(t)));
                it.title = t;
            }
        }
        if spec.contains_key("description") {
            it.body.description = text(spec.get("description"), 10000);
            body = true;
        }
        if spec.contains_key("appendDescription") {
            let add = frontmatter::js_trim(&text(spec.get("appendDescription"), 10000)).to_string();
            if !add.is_empty() {
                it.body.description = if it.body.description.is_empty() {
                    add
                } else {
                    format!("{}\n\n{add}", it.body.description)
                };
                body = true;
            }
        }
        let mut notes = Vec::new();
        if spec.contains_key("criteria") {
            let list = criteria(spec.get("criteria"));
            if proposed {
                // A worker or reviewer only proposes criteria; the user takes them or not.
                let texts: Vec<&String> = list.iter().map(|(t, _)| t).collect();
                let mut more = Map::new();
                more.insert("criteria".into(), json!(texts));
                log_by(p, &id, by(who), "proposal", more)?;
                notes.push("criteria proposed to the user");
            } else {
                it.body.criteria = list;
                body = true;
            }
        }
        if spec.contains_key("flags") {
            it.flags = match spec.get("flags") {
                Some(Value::Array(l)) => l
                    .iter()
                    .map(flag_word)
                    .filter(|f| !f.is_empty())
                    .take(20)
                    .collect(),
                _ => Vec::new(),
            };
            lines.push(("flags", json!(it.flags)));
        }
        if spec.contains_key("size") {
            it.size = size_word(spec.get("size"));
            let v = if it.size.is_empty() {
                Value::Null
            } else {
                json!(it.size)
            };
            lines.push(("size", v));
        }
        let written = now.write(lines, body.then_some(&it.body))?;
        let it = Item {
            rev: written.rev,
            ..it
        };
        let keys: Vec<&String> = spec.keys().filter(|k| *k != "item").collect();
        let mut more = Map::new();
        more.insert("fields".into(), json!(keys));
        log_by(p, &it.id, by(who), "edit", more)?;
        items.insert(it.id.clone(), Entry::Item(Box::new(it.clone())));
        let mut brief = brief_in(p, &items, &it);
        if !notes.is_empty() {
            brief["notes"] = json!(notes);
        }
        out.push(brief);
    }
    Ok(())
}

/// Who a log line says made a change: the user, or the agent.
fn by(who: Option<&Who>) -> &str {
    who.map_or("user", |w| w.by.as_str())
}

/// The project as it is with `items` instead of its own.
pub(super) fn with_items(p: &Project, items: Items) -> Project {
    Project {
        id: p.id.clone(),
        dir: p.dir.clone(),
        folder: p.folder.clone(),
        personal: p.personal,
        config: p.config.clone(),
        runtime: p.runtime.clone(),
        items,
        texts: p.texts,
    }
}

/// Answers one of [`OPS`].
pub fn call(all: &Projects, op: &str, args: &Map<String, Value>) -> Result<Value, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let p = all.project_for_item(args)?;
    match op {
        "item.edit" => edit(p, args),
        "item.move" => move_item(p, args),
        "items.update" => update(p, args, None),
        other => Err(HubError::new(
            faustian_proto::ErrorCode::UnknownOp,
            format!("unknown operation: {other}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v2's `flagWord` and `sizeWord` give these.
    #[test]
    fn flags_and_sizes_are_the_words_v2_keeps() {
        for (given, want) in [
            (json!(" Needs Design "), "needs-design"),
            (json!("risky!!"), "risky"),
            (json!("--a  b--"), "a-b"),
            (json!("Çok/önemli"), "çok-önemli"),
            (json!(5), "5"),
            (json!(0), ""),
            (json!(null), ""),
            (
                json!("x".repeat(50)),
                "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            ),
        ] {
            assert_eq!(flag_word(&given), want, "{given}");
        }
        for (given, want) in [(json!(" m "), "M"), (json!("XL"), ""), (json!(""), "")] {
            assert_eq!(size_word(Some(&given)), want, "{given}");
        }
        assert_eq!(size_word(None), "");
    }
}
