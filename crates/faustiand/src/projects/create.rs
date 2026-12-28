//! Making and deleting work items (`items.create`, `item.delete`; dvvkc0), as v2's projects
//! service does (`createItems`, `item.delete`).
//!
//! `items.create` makes a batch of items, nested, under a parent (the goal by default), after
//! its last child: each gets a new id and an order key after the one before, its file written as
//! v2 writes a new item and its log a `created` line. Then the batch's dependencies (`after` and
//! `blockedBy`: a title of the batch, or any item's id, number or title) are set where they can
//! be; what cannot (no such item, itself, a cycle) is said in `problems`, and the rest is made.
//!
//! `item.delete` removes an item's file and log (one that cannot be read too), and the items
//! under it only when asked (`withChildren`); the goal is never deleted. Their runtime entries
//! go with them.
//!
//! From the Faustian app (any other connection is refused in [`super::call`]), or from a chat's
//! agent ([`super::agent`]): then under its own item by default and only where [`model::may`]
//! lets it, with no owner, made by `agent` (a planner's: `planner`, and drafts), its name in the
//! logs.

use super::agent::Who;
use super::edit::{flag_word, size_word, text, with_items};
use super::model::{self, Entry, Item};
use super::write::{self, bad_coded, failed};
use super::{Project, Projects, frontmatter, start};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

/// The ops this module answers.
pub const OPS: [&str; 2] = ["items.create", "item.delete"];

/// v2's `countBatch` of a call's `items`: how many items it makes, nested ones too.
pub(super) fn count_batch(list: Option<&Value>) -> Result<usize, HubError> {
    count(list, 0)
}

/// v2's `countBatch`: every item an object with a title, at most six levels under the first.
fn count(list: Option<&Value>, depth: usize) -> Result<usize, HubError> {
    let Some(Value::Array(list)) = list else {
        return Err(bad_coded(
            "items_not_a_list",
            json!({}),
            "items must be a list",
        ));
    };
    if depth > 6 {
        return Err(bad_coded(
            "items_too_deep",
            json!({}),
            "items are nested too deep",
        ));
    }
    let mut n = 0;
    for spec in list {
        let Value::Object(o) = spec else {
            return Err(bad_coded(
                "item_not_an_object",
                json!({}),
                "every item must be an object with a title",
            ));
        };
        if frontmatter::js_trim(&text(o.get("title"), 200)).is_empty() {
            return Err(bad_coded(
                "item_title_needed",
                json!({}),
                "every item needs a title",
            ));
        }
        let children = o.get("children").filter(|c| super::truthy(c));
        n += 1 + match children {
            Some(c) => count(Some(c), depth + 1)?,
            None => 0,
        };
    }
    Ok(n)
}

/// One new item's file and what it says.
struct Made {
    item: Item,
    file: std::path::PathBuf,
    text: String,
    after: Vec<Value>,
}

/// The batch being made: v2's `make`, one item and its children.
struct Batch<'a> {
    p: &'a Project,
    draft: bool,
    /// Its owner (the user's: `user`; an agent's: none), who made it (`createdBy`) and who the
    /// log says made it (`by`).
    owner: &'a str,
    created_by: &'a str,
    by: &'a str,
    taken: HashSet<String>,
    by_title: HashMap<String, String>,
    made: Vec<Made>,
}

impl Batch<'_> {
    fn make(
        &mut self,
        spec: &Map<String, Value>,
        parent: &str,
        prev: &str,
    ) -> Result<(String, Value), HubError> {
        let id = model::new_id(&self.taken);
        self.taken.insert(id.clone());
        let order = model::between(prev, "").unwrap_or_else(|| format!("{prev}n"));
        let title = frontmatter::js_trim(&text(spec.get("title"), 200)).to_string();
        let flags: Vec<String> = match spec.get("flags") {
            Some(Value::Array(l)) => l
                .iter()
                .map(flag_word)
                .filter(|f| !f.is_empty())
                .take(20)
                .collect(),
            _ => Vec::new(),
        };
        let criteria: Vec<(String, bool)> = match spec.get("criteria") {
            Some(Value::Array(l)) => l
                .iter()
                .map(|c| {
                    let t = match c {
                        Value::Object(o) => text(o.get("text"), 1000),
                        other => text(Some(other), 1000),
                    };
                    (frontmatter::js_trim(&t).to_string(), false)
                })
                .filter(|(t, _)| !t.is_empty())
                .take(50)
                .collect(),
            _ => Vec::new(),
        };
        let size = size_word(spec.get("size"));
        let now = write::now_iso();
        let item = Item {
            id: id.clone(),
            parent: Some(parent.to_string()),
            order: order.clone(),
            title: title.clone(),
            status: "todo".into(),
            flags,
            owner: self.owner.into(),
            folder: String::new(),
            branch: String::new(),
            blocked_by: Vec::new(),
            pr: String::new(),
            size,
            created_by: self.created_by.into(),
            draft: self.draft,
            created: now.clone(),
            updated: now.clone(),
            rev: 1,
            body: frontmatter::Body {
                description: text(spec.get("description"), 10000),
                criteria,
                result: String::new(),
            },
            settings: Map::new(),
        };
        // v2's `writeItem` of a new item: its fields in v2's order, the empty ones left out.
        let mut fields: Vec<(&str, Value)> = vec![
            ("id", json!(id)),
            ("parent", json!(parent)),
            ("order", json!(order)),
            ("title", json!(title)),
            ("status", json!("todo")),
            ("flags", json!(item.flags)),
        ];
        if !self.owner.is_empty() {
            fields.push(("owner", json!(self.owner)));
        }
        if !item.size.is_empty() {
            fields.push(("size", json!(item.size)));
        }
        fields.push(("createdBy", json!(self.created_by)));
        if self.draft {
            fields.push(("draft", json!(true)));
        }
        fields.push(("created", json!(now)));
        fields.push(("updated", json!(now)));
        fields.push(("rev", json!(1)));
        let text = write::set_body(&write::set_fields("---\n---\n", &fields)?, &item.body)?;
        write::writable(self.p, &id)?;
        let file = self.p.dir.join("items").join(format!("{id}.md"));
        write::replace(&file, None, &text)?;
        let mut entry = Map::new();
        entry.insert("by".into(), json!(self.by));
        entry.insert("kind".into(), json!("created"));
        if self.draft {
            entry.insert("draft".into(), json!(true));
        }
        write::append_log(&self.p.dir, &id, entry)?;
        self.by_title.insert(title.to_lowercase(), id.clone());
        let list = |k: &str| match spec.get(k) {
            Some(Value::Array(l)) => l.clone(),
            _ => Vec::new(),
        };
        let mut after = list("after");
        after.extend(list("blockedBy"));
        self.made.push(Made {
            item,
            file,
            text,
            after,
        });
        let mut children = Vec::new();
        let mut prev = String::new();
        if let Some(Value::Array(kids)) = spec.get("children") {
            for c in kids {
                if let Value::Object(c) = c {
                    let (o, out) = self.make(c, &id, &prev)?;
                    prev = o;
                    children.push(out);
                }
            }
        }
        let mut out = Map::new();
        out.insert("id".into(), json!(id));
        out.insert("title".into(), json!(title));
        if !children.is_empty() {
            out.insert("children".into(), Value::Array(children));
        }
        Ok((order, Value::Object(out)))
    }
}

/// v2's `String(ref)` cut to 200 and trimmed: a dependency as the call names it.
fn reference(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        other => other.to_string(),
    };
    frontmatter::js_trim(&text(Some(&json!(s)), 200)).to_string()
}

/// Each answer's outline number, as v2 adds it.
fn numbered(list: &mut [Value], numbers: &HashMap<String, String>) {
    for x in list {
        let id = x["id"].as_str().unwrap_or_default().to_string();
        let o = x.as_object_mut().expect("an answer is an object");
        o.insert(
            "number".into(),
            json!(numbers.get(&id).cloned().unwrap_or_default()),
        );
        if let Some(Value::Array(c)) = o.get_mut("children") {
            numbered(c, numbers);
        }
    }
}

/// `items.create` in `p`, by the user or, `who`, an agent (nothing is made when it may not).
pub(super) fn create(
    p: &Project,
    args: &Map<String, Value>,
    who: Option<&Who>,
) -> Result<Value, HubError> {
    let root = p.root_id();
    let own = who.and_then(|w| w.own_in(p));
    let parent = match (args.get("parent").filter(|v| super::truthy(v)), own) {
        (Some(r), _) => p.item_of(Some(&reference(r)))?.id.clone(),
        (None, Some(own)) => own.to_string(),
        (None, None) => match p.items.get(&root).and_then(Entry::item) {
            Some(r) => r.id.clone(),
            None => return Err(bad_coded("item_no_parent", json!({}), "no parent item")),
        },
    };
    if let Some(w) = who
        && let Some(no) = w.refusal(
            p,
            &p.items,
            "create",
            p.items.get(&parent).and_then(Entry::item),
        )
    {
        return Err(no);
    }
    count(args.get("items"), 0)?;
    let planner = who.is_some_and(Who::planner);
    let (owner, created_by, by) = match who {
        None => ("user", "user", "user"),
        Some(w) => ("", if planner { "planner" } else { "agent" }, w.by.as_str()),
    };
    let mut batch = Batch {
        p,
        draft: planner || args.get("draft").is_some_and(super::truthy),
        owner,
        created_by,
        by,
        taken: p.items.keys().cloned().collect(),
        by_title: HashMap::new(),
        made: Vec::new(),
    };
    let idx = model::index(&p.items, &root);
    let mut prev = idx
        .children_of(&parent)
        .last()
        .and_then(|id| p.items.get(id).and_then(Entry::item))
        .map(|i| i.order.clone())
        .unwrap_or_default();
    let mut out = Vec::new();
    if let Some(Value::Array(specs)) = args.get("items") {
        for spec in specs {
            if let Value::Object(spec) = spec {
                let (o, x) = batch.make(spec, &parent, &prev)?;
                prev = o;
                out.push(x);
            }
        }
    }
    // The project with the batch in it: a dependency may name an item of it.
    let mut items = p.items.clone();
    for m in &batch.made {
        items.insert(m.item.id.clone(), Entry::Item(Box::new(m.item.clone())));
    }
    let mut now = with_items(p, items);
    let mut problems = Vec::new();
    for i in 0..batch.made.len() {
        if batch.made[i].after.is_empty() {
            continue;
        }
        let (id, title) = (
            batch.made[i].item.id.clone(),
            batch.made[i].item.title.clone(),
        );
        let mut ids = Vec::new();
        for r in batch.made[i].after.clone() {
            let t = reference(&r);
            let found = batch
                .by_title
                .get(&t.to_lowercase())
                .cloned()
                .or_else(|| now.item_of(Some(&t)).ok().map(|x| x.id.clone()));
            match found {
                Some(f) if f != id => ids.push(f),
                _ => problems.push(format!("{title}: no item {t} to wait for")),
            }
        }
        if ids.is_empty() {
            continue;
        }
        if model::makes_cycle(&now.items, &id, &ids) {
            problems.push(format!("{title}: its dependencies would make a cycle"));
            continue;
        }
        let mut seen = HashSet::new();
        ids.retain(|x| seen.insert(x.clone()));
        let m = &mut batch.made[i];
        m.item.blocked_by = ids.clone();
        m.item.rev += 1;
        let new = write::set_fields(
            &m.text,
            &[
                ("blockedBy", json!(ids)),
                ("updated", json!(write::now_iso())),
                ("rev", json!(m.item.rev)),
            ],
        )?;
        write::replace(&m.file, Some(m.text.as_bytes()), &new)?;
        m.text = new;
        now.items
            .insert(id.clone(), Entry::Item(Box::new(m.item.clone())));
    }
    let idx = model::index(&now.items, &root);
    numbered(&mut out, &idx.numbers);
    let mut answer = Map::new();
    answer.insert("items".into(), Value::Array(out));
    if !problems.is_empty() {
        answer.insert("problems".into(), json!(problems));
    }
    Ok(Value::Object(answer))
}

/// The item a delete names: as [`Project::item_of`] finds it, or one whose file cannot be read,
/// by its id (v2's `allowError`).
fn target(p: &Project, r: Option<&str>) -> Result<String, HubError> {
    match p.item_of(r) {
        Ok(i) => Ok(i.id.clone()),
        Err(e) => {
            let t = frontmatter::js_trim(r.unwrap_or_default());
            match p.items.get(t) {
                Some(Entry::Error { .. }) => Ok(t.to_string()),
                _ => Err(e),
            }
        }
    }
}

fn delete(all: &Projects, p: &Project, args: &Map<String, Value>) -> Result<Value, HubError> {
    let root = p.root_id();
    let id = target(p, args.get("item").and_then(Value::as_str))?;
    if id == root {
        return Err(bad_coded(
            "item_goal_kept",
            json!({}),
            "the project's goal cannot be deleted",
        ));
    }
    let idx = model::index(&p.items, &root);
    let kids = idx.children_of(&id).len();
    if kids > 0 && !args.get("withChildren").is_some_and(super::truthy) {
        return Err(bad_coded(
            "item_has_children",
            json!({"count": kids}),
            format!("it has {kids} items under it; give withChildren to delete them too"),
        ));
    }
    let mut gone = Vec::new();
    let mut walk = vec![id];
    while let Some(x) = walk.pop() {
        walk.extend(idx.children_of(&x).iter().rev().cloned());
        gone.push(x);
    }
    for x in &gone {
        write::writable(p, x)?;
    }
    let items = p.dir.join("items");
    for x in &gone {
        for f in [format!("{x}.md"), format!("{x}.log.jsonl")] {
            match std::fs::remove_file(items.join(&f)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(failed(format!("{f} could not be deleted: {e}")));
                }
                _ => {}
            }
        }
    }
    start::forget_items(&all.base.join(&p.id).join("runtime.json"), &p.folder, &gone)?;
    Ok(json!({"deleted": gone}))
}

/// Answers one of [`OPS`].
pub fn call(all: &Projects, op: &str, args: &Map<String, Value>) -> Result<Value, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let p = all.project_for_item(args)?;
    match op {
        "items.create" => create(p, args, None),
        "item.delete" => delete(all, p, args),
        other => Err(HubError::new(
            faustian_proto::ErrorCode::UnknownOp,
            format!("unknown operation: {other}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v2's `countBatch` refusals, each with a code for the page.
    #[test]
    fn a_batch_is_checked_as_v2_checks_it() {
        let deep = (0..8).fold(
            json!([{"title": "leaf"}]),
            |c, _| json!([{"title": "t", "children": c}]),
        );
        for (items, want) in [
            (
                json!("x"),
                Err(("items must be a list", "items_not_a_list")),
            ),
            (
                json!([5]),
                Err((
                    "every item must be an object with a title",
                    "item_not_an_object",
                )),
            ),
            (
                json!([{"title": " \n "}]),
                Err(("every item needs a title", "item_title_needed")),
            ),
            (
                json!([{"title": "a", "children": "b"}]),
                Err(("items must be a list", "items_not_a_list")),
            ),
            (deep, Err(("items are nested too deep", "items_too_deep"))),
            (
                json!([{"title": "a", "children": [{"title": "b"}, {"title": "c"}]}, {"title": "d"}]),
                Ok(4),
            ),
        ] {
            let got = count(Some(&items), 0).map_err(|e| {
                let code = e.detail.as_ref().unwrap()["code"]
                    .as_str()
                    .unwrap()
                    .to_string();
                (e.message, code)
            });
            let want = want.map_err(|(m, c)| (m.to_string(), c.to_string()));
            assert_eq!(got, want, "{items}");
        }
    }
}
