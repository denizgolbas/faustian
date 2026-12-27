//! A planner's draft versions on the projects view, as v2's Planla keeps them (its
//! `extension/shell/areas/projeler.js`: `draftTree`, `planDiff`, `planOut`, `undoPlan`): the
//! drafts under an item as a version stores them, what changed from the version before, and
//! what "Geri al" makes again. The hub keeps the versions (`plan.versions`, `plan.saveVersion`,
//! `plan.dropVersion`, dvvkc0's #904); the pane says when one is kept.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// How deep a version goes: the hub refuses one deeper (its `version_items`, v2's).
const LEVELS: usize = 6;

/// At most `max` characters of `v` (a string), as v2's `clip`.
fn clip(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or("").chars().take(max).collect()
}

/// The trimmed strings of a list, the empty ones left out, at most `most` of at most `max`
/// characters (as the hub keeps a version's criteria and `after`).
fn words(list: impl Iterator<Item = String>, max: usize, most: usize) -> Vec<Value> {
    list.map(|w| w.chars().take(max).collect::<String>().trim().to_string())
        .filter(|w| !w.is_empty())
        .take(most)
        .map(Value::String)
        .collect()
}

/// S, M or L; anything else none (the hub's `size_word`).
fn size(v: &Value) -> String {
    let s = v.as_str().unwrap_or("").trim().to_uppercase();
    if ["S", "M", "L"].contains(&s.as_str()) {
        s
    } else {
        String::new()
    }
}

/// The drafts under `id` in the snapshot `snap` as a version stores them (v2's `draftTree`, as
/// the hub keeps it): nested, in their order, each `{key, title, description, size, criteria,
/// after, children}`, what an item waits for by its title. At most [`LEVELS`] deep.
pub fn draft_tree(snap: &Value, id: &str) -> Value {
    let items: Vec<&Value> = snap["items"]
        .as_array()
        .map(|l| l.iter().filter(|i| i["error"].is_null()).collect())
        .unwrap_or_default();
    let by_id: BTreeMap<&str, &Value> = items
        .iter()
        .filter_map(|i| Some((i["id"].as_str()?, *i)))
        .collect();
    fn walk(
        items: &[&Value],
        by_id: &BTreeMap<&str, &Value>,
        parent: &str,
        depth: usize,
    ) -> Vec<Value> {
        if depth >= LEVELS {
            return vec![];
        }
        let mut kids: Vec<&Value> = items
            .iter()
            .copied()
            .filter(|i| i["draft"] == true && i["parent"].as_str() == Some(parent))
            .collect();
        // v2's `byOrder`: by `order`, then by id.
        kids.sort_by(|a, b| {
            let o = |x: &Value| x["order"].as_str().unwrap_or("").to_string();
            o(a).cmp(&o(b))
                .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
        });
        kids.iter()
            .map(|i| {
                let id = i["id"].as_str().unwrap_or("");
                let criteria = i["criteria"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| clip(&c["text"], 1000));
                let after = i["blockedBy"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|b| by_id.get(b.as_str()?))
                    .map(|b| clip(&b["title"], 200));
                json!({
                    "key": id.chars().take(64).collect::<String>(),
                    "title": clip(&i["title"], 200).trim(),
                    "description": clip(&i["description"], 4000),
                    "size": size(&i["size"]),
                    "criteria": words(criteria, 1000, 50),
                    "after": words(after, 200, 20),
                    "children": walk(items, by_id, id, depth + 1),
                })
            })
            .collect()
    }
    Value::Array(walk(&items, &by_id, id, 0))
}

/// One item of a version: the item, its parent's title in lower case, its place among the
/// items beside it.
type Flat = (Value, String, usize);

/// A version's items flat, by their title in lower case (v2's `flatVersion`, a `Map`): the
/// titles in the order first met, and each one's last item.
fn flat(items: &Value) -> (Vec<String>, BTreeMap<String, Flat>) {
    let mut order = Vec::new();
    let mut by = BTreeMap::new();
    fn walk(list: &Value, parent: &str, order: &mut Vec<String>, by: &mut BTreeMap<String, Flat>) {
        for (index, x) in list.as_array().into_iter().flatten().enumerate() {
            let key = x["title"].as_str().unwrap_or("").trim().to_lowercase();
            if by
                .insert(key.clone(), (x.clone(), parent.to_string(), index))
                .is_none()
            {
                order.push(key.clone());
            }
            walk(&x["children"], &key, order, by);
        }
    }
    walk(items, "", &mut order, &mut by);
    (order, by)
}

/// The texts of a list of strings.
fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect()
}

/// What changed from the version `prev` to `cur` (v2's `planDiff`): `marks` per title in lower
/// case, `new`, `moved`, `changed` or `+N` (only criteria added); `dropped`, the criteria taken
/// out of each; `removed`, the items taken out (`{title, parent}`). Among the items kept beside
/// each other under the same parent, the ones out of the longest run still in the old order
/// moved: one put above another is the one marked, not both.
pub fn diff(prev: Option<&Value>, cur: &Value) -> Value {
    let Some(prev) = prev else {
        return json!({"marks": {}, "dropped": {}, "removed": []});
    };
    let (a_order, a) = flat(prev);
    let (_, b) = flat(cur);
    let mut stayed: BTreeSet<String> = BTreeSet::new();
    // In the order of `cur`: the items of each parent, as they stand there.
    let mut order: Vec<(String, String, usize)> = b
        .iter()
        .map(|(k, (_, parent, index))| (parent.clone(), k.clone(), *index))
        .collect();
    order.sort_by(|x, y| x.0.cmp(&y.0).then(x.2.cmp(&y.2)));
    let parents: BTreeSet<String> = order.iter().map(|(p, _, _)| p.clone()).collect();
    for parent in parents {
        let kids: Vec<&String> = order
            .iter()
            .filter(|(p, k, _)| *p == parent && a.get(k).is_some_and(|o| o.1 == parent))
            .map(|(_, k, _)| k)
            .collect();
        let seq: Vec<usize> = kids.iter().map(|k| a[*k].2).collect();
        // The longest run in the old order (patience sorting, as v2's).
        let mut tails: Vec<usize> = Vec::new();
        let mut prev_of: Vec<Option<usize>> = vec![None; seq.len()];
        for (i, v) in seq.iter().enumerate() {
            let at = tails.partition_point(|&t| seq[t] < *v);
            prev_of[i] = at.checked_sub(1).map(|j| tails[j]);
            if at == tails.len() {
                tails.push(i);
            } else {
                tails[at] = i;
            }
        }
        let mut i = tails.last().copied();
        while let Some(at) = i {
            stayed.insert(kids[at].clone());
            i = prev_of[at];
        }
    }
    let mut marks = Map::new();
    let mut dropped = Map::new();
    for (t, (x, parent, _)) in &b {
        let Some((old, old_parent, _)) = a.get(t) else {
            marks.insert(t.clone(), json!("new"));
            continue;
        };
        let moved = old_parent != parent || !stayed.contains(t);
        let ca = texts(&old["criteria"]);
        let cb = texts(&x["criteria"]);
        let gone: Vec<&String> = ca.iter().filter(|c| !cb.contains(c)).collect();
        let added = cb.iter().filter(|c| !ca.contains(c)).count();
        if !gone.is_empty() {
            dropped.insert(t.clone(), json!(gone));
        }
        let other = old["description"] != x["description"]
            || old["size"].as_str().unwrap_or("") != x["size"].as_str().unwrap_or("")
            || texts(&old["after"]) != texts(&x["after"]);
        if moved {
            marks.insert(t.clone(), json!("moved"));
        } else if !gone.is_empty() || other {
            marks.insert(t.clone(), json!("changed"));
        } else if added > 0 {
            marks.insert(t.clone(), json!(format!("+{added}")));
        }
    }
    let removed: Vec<Value> = a_order
        .iter()
        .filter(|t| !b.contains_key(*t))
        .map(|t| {
            let (x, parent, _) = &a[t];
            json!({"title": x["title"], "parent": parent})
        })
        .collect();
    json!({"marks": marks, "dropped": dropped, "removed": removed})
}

/// A version's items without their item ids (`key`): drafts made again ("Geri al") have new
/// ids and are the same version.
fn keyless(items: &Value) -> Value {
    match items {
        Value::Array(l) => Value::Array(l.iter().map(keyless).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .filter(|(k, _)| *k != "key")
                .map(|(k, v)| {
                    (
                        k.clone(),
                        if k == "children" {
                            keyless(v)
                        } else {
                            v.clone()
                        },
                    )
                })
                .collect(),
        ),
        v => v.clone(),
    }
}

/// Whether the drafts `cur` are the version `v` kept (its ids aside).
pub fn is(v: &Value, cur: &Value) -> bool {
    keyless(&v["items"]) == keyless(cur)
}

/// What the page shows of an item's versions with its drafts `cur` now (v2's `planOut`):
/// `version` (the one the drafts are, counting the one not kept yet), `canUndo` (a version
/// before it), and [`diff`] from that one.
pub fn view(versions: &[Value], cur: &Value) -> Value {
    let last = versions.last();
    let same = last.is_some_and(|l| is(l, cur));
    let any = cur.as_array().is_some_and(|l| !l.is_empty());
    let prev = if same {
        versions.len().checked_sub(2).map(|i| &versions[i])
    } else {
        last
    };
    let mut out = diff(prev.map(|p| &p["items"]), cur);
    out["version"] = json!(versions.len() + usize::from(!same && any));
    out["canUndo"] = json!(prev.is_some());
    out
}

/// "Geri al": the version the drafts go back to, and whether the last one is forgotten after
/// (the drafts now are it); none when there is none before.
pub fn undo(versions: &[Value], cur: &Value) -> Option<(Value, bool)> {
    let same = versions.last().is_some_and(|l| is(l, cur));
    let prev = if same {
        versions.len().checked_sub(2).map(|i| &versions[i])
    } else {
        versions.last()
    };
    prev.map(|p| (p["items"].clone(), same))
}

/// How many items under `id` that are no drafts sit under a draft (at any depth, the draft
/// under `id`): the hub's `plan.discard` deletes them with it, so "Geri al" asks before (v3's,
/// not v2's: v2 deleted them unasked).
pub fn kept_under_drafts(snap: &Value, id: &str) -> usize {
    let items: Vec<&Value> = snap["items"]
        .as_array()
        .map(|l| l.iter().filter(|i| i["error"].is_null()).collect())
        .unwrap_or_default();
    let by_id: BTreeMap<&str, &Value> = items
        .iter()
        .filter_map(|i| Some((i["id"].as_str()?, *i)))
        .collect();
    items
        .iter()
        .filter(|i| i["draft"] != true && i["id"] != id)
        .filter(|i| {
            // Up to `id`: whether a draft is on the way.
            let mut draft = false;
            let mut at = i["parent"].as_str();
            for _ in 0..64 {
                let Some(p) = at else { return false };
                if p == id {
                    return draft;
                }
                let Some(up) = by_id.get(p) else { return false };
                draft |= up["draft"] == true;
                at = up["parent"].as_str();
            }
            false
        })
        .count()
}

/// A version's items as `items.create` makes them (v2's `undoPlan`'s `spec`): each with its
/// title, criteria and children, its description, size and what it waits for when it has them.
pub fn spec(items: &Value) -> Value {
    Value::Array(
        items
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| {
                let mut o = Map::new();
                o.insert("title".into(), x["title"].clone());
                if x["description"].as_str().is_some_and(|d| !d.is_empty()) {
                    o.insert("description".into(), x["description"].clone());
                }
                o.insert("criteria".into(), x["criteria"].clone());
                if x["size"].as_str().is_some_and(|s| !s.is_empty()) {
                    o.insert("size".into(), x["size"].clone());
                }
                if x["after"].as_array().is_some_and(|a| !a.is_empty()) {
                    o.insert("after".into(), x["after"].clone());
                }
                if x["children"].as_array().is_some_and(|c| !c.is_empty()) {
                    o.insert("children".into(), spec(&x["children"]));
                }
                Value::Object(o)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(id: &str, parent: &str, title: &str, order: &str) -> Value {
        json!({"id": id, "parent": parent, "title": title, "order": order, "draft": true,
            "description": "", "criteria": [{"text": "a", "done": false}], "blockedBy": []})
    }

    /// The drafts under an item, nested and in their order, the rest left out.
    #[test]
    fn the_draft_tree_is_the_drafts_under_the_item_in_their_order() {
        let mut b = it("b", "r", " B ", "2");
        b["blockedBy"] = json!(["a"]);
        b["size"] = json!("m");
        let snap = json!({"items": [
            {"id": "r", "title": "Goal"}, b, it("a", "r", "A", "1"), it("c", "a", "C", "1"),
            {"id": "k", "parent": "r", "title": "Kept", "order": "0"},
            {"id": "e", "error": "bad"}]});
        let tree = draft_tree(&snap, "r");
        let titles: Vec<&str> = tree
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles, ["A", "B"]);
        assert_eq!(tree[0]["children"][0]["title"], "C");
        assert_eq!(tree[1]["after"], json!(["A"]));
        assert_eq!(tree[1]["size"], "M");
        assert_eq!(tree[1]["criteria"], json!(["a"]));
    }

    /// New, moved (the one put above, not both), changed, criteria added, and taken out.
    #[test]
    fn what_changed_from_the_version_before() {
        let v = |t: &str, c: &[&str]| json!({"title": t, "criteria": c, "description": "", "size": "", "after": [], "children": []});
        let prev = json!([
            v("A", &["x"]),
            v("B", &["y"]),
            v("C", &["z"]),
            v("Gone", &[])
        ]);
        let cur = json!([
            v("C", &["z"]),
            v("A", &["x", "w"]),
            v("B", &[]),
            v("New", &[])
        ]);
        let d = diff(Some(&prev), &cur);
        assert_eq!(
            d["marks"],
            json!({"c": "moved", "a": "+1", "b": "changed", "new": "new"})
        );
        assert_eq!(d["dropped"], json!({"b": ["y"]}));
        assert_eq!(d["removed"], json!([{"title": "Gone", "parent": ""}]));
        assert_eq!(
            diff(None, &cur),
            json!({"marks": {}, "dropped": {}, "removed": []})
        );
    }

    /// The version count and "Geri al" as v2's: the drafts as the last version kept go back to
    /// the one before, which is forgotten after; drafts not kept yet go back to the last.
    #[test]
    fn the_version_and_what_geri_al_goes_back_to() {
        let one = json!([{"title": "A"}]);
        let two = json!([{"title": "A"}, {"title": "B"}]);
        let kept = [json!({"items": one}), json!({"items": two})];
        let v = view(&kept, &two);
        assert_eq!(
            (v["version"].clone(), v["canUndo"].clone()),
            (json!(2), json!(true))
        );
        assert_eq!(undo(&kept, &two), Some((one.clone(), true)));
        let three = json!([{"title": "C"}]);
        let v = view(&kept, &three);
        assert_eq!(v["version"], 3);
        assert_eq!(undo(&kept, &three), Some((two.clone(), false)));
        assert_eq!(undo(&kept[..1], &one), None);
        assert_eq!(view(&[], &json!([]))["version"], 0);
        // Made again with new ids: the same version.
        let again = json!([{"key": "n1", "title": "A"}, {"key": "n2", "title": "B"}]);
        assert_eq!(view(&kept, &again)["version"], 2);
    }

    /// The items no draft under a draft under the item, at any depth; none under it otherwise.
    #[test]
    fn the_items_no_draft_under_a_draft_are_counted() {
        let snap = json!({"items": [
            {"id": "r", "title": "Goal"},
            {"id": "a", "parent": "r", "title": "Phase"},
            {"id": "d", "parent": "a", "title": "Draft", "draft": true},
            {"id": "k", "parent": "d", "title": "Kept"},
            {"id": "k2", "parent": "k", "title": "Kept, too"},
            {"id": "d2", "parent": "d", "title": "Draft under", "draft": true},
            {"id": "n", "parent": "a", "title": "Not under a draft"},
            {"id": "e", "error": "bad"}]});
        assert_eq!(kept_under_drafts(&snap, "a"), 2);
        assert_eq!(kept_under_drafts(&snap, "r"), 2);
        assert_eq!(
            kept_under_drafts(&snap, "d"),
            0,
            "under it, not under a draft under it"
        );
        assert_eq!(kept_under_drafts(&snap, "n"), 0);
    }

    /// `items.create`'s shape: no empty description, size, `after` or children.
    #[test]
    fn a_version_is_made_again_as_items_create_takes_it() {
        let items = json!([{"key": "k", "title": "A", "description": "", "size": "", "criteria": ["c"],
            "after": [], "children": [{"title": "B", "description": "d", "size": "S", "criteria": [],
            "after": ["A"], "children": []}]}]);
        assert_eq!(
            spec(&items),
            json!([{"title": "A", "criteria": ["c"], "children": [
                {"title": "B", "description": "d", "criteria": [], "size": "S", "after": ["A"]}]}])
        );
    }
}
