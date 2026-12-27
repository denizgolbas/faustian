//! The work item model, as v2's `extension/workitems/model.js` has it: the tree with its outline
//! numbers, dependencies, and the progress roll-up (never stored in the files).

use super::frontmatter::{self, Scalar};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const STATUSES: [&str; 7] = [
    "todo", "running", "done", "toReview", "accepted", "reopened", "dropped",
];

/// The fields of a work item file v2 knows; any other is kept as it is, and not shown.
pub const PUBLIC_FIELDS: [&str; 17] = [
    "id",
    "parent",
    "order",
    "title",
    "status",
    "flags",
    "owner",
    "folder",
    "branch",
    "blockedBy",
    "pr",
    "size",
    "createdBy",
    "draft",
    "created",
    "updated",
    "rev",
];

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub parent: Option<String>,
    pub order: String,
    pub title: String,
    pub status: String,
    pub flags: Vec<String>,
    pub owner: String,
    pub folder: String,
    pub branch: String,
    pub blocked_by: Vec<String>,
    pub pr: String,
    pub size: String,
    pub created_by: String,
    pub draft: bool,
    pub created: String,
    pub updated: String,
    pub rev: i64,
    pub body: frontmatter::Body,
}

/// An item file: read, or the reason it cannot be.
#[derive(Clone, Debug)]
pub enum Entry {
    Item(Box<Item>),
    /// `error` and `file` (a full path) as v2 says them; `path` (from the project's folder),
    /// `line`, `code` and `args` for a page to say it in the user's language.
    Error {
        error: String,
        file: String,
        path: String,
        line: Option<usize>,
        code: &'static str,
        args: Value,
    },
}

impl Entry {
    pub fn item(&self) -> Option<&Item> {
        match self {
            Entry::Item(i) => Some(i),
            Entry::Error { .. } => None,
        }
    }
}

pub type Items = BTreeMap<String, Entry>;

fn list(v: Option<&Scalar>) -> Vec<String> {
    match v {
        None | Some(Scalar::Null) => Vec::new(),
        Some(Scalar::List(l)) => l.clone(),
        Some(s) => vec![s.js_string()],
    }
}

/// An item from its file's text (v2's `readItem`). `file`: its full path; `path`: from the
/// project's folder (`items/<id>.md`).
pub fn read_item(text: &str, id: &str, file: &str, path: &str) -> Entry {
    match read_item_inner(text, id) {
        Ok(item) => Entry::Item(Box::new(item)),
        Err(e) => Entry::Error {
            error: e.msg,
            file: file.to_string(),
            path: path.to_string(),
            line: e.line,
            code: e.code,
            args: *e.args,
        },
    }
}

fn read_item_inner(text: &str, id: &str) -> Result<Item, frontmatter::FrontMatterError> {
    let (data, body) = frontmatter::parse(text)?;
    let field = |k: &str| data.iter().find(|(x, _, _)| x == k);
    let get = |k: &str| field(k).map(|(_, v, _)| v);
    if let Some((_, v, at)) = field("id")
        && v.js_string() != id
    {
        return Err(frontmatter::FrontMatterError::new(
            "id_not_file_name",
            json!({"id": v.js_string()}),
            format!("its id {} is not its file name", v.js_string()),
        )
        .at(*at));
    }
    if let Some((_, v, at)) = field("status")
        && !matches!(v, Scalar::Str(s) if STATUSES.contains(&s.as_str()))
    {
        return Err(frontmatter::FrontMatterError::new(
            "unknown_status",
            json!({"status": v.js_string(), "valid": STATUSES}),
            format!("unknown status {}", v.js_string()),
        )
        .at(*at));
    }
    let text_or = |k: &str, default: &str| match get(k) {
        None | Some(Scalar::Null) => default.to_string(),
        Some(v) => v.js_string(),
    };
    let truthy_or_empty = |k: &str| match get(k) {
        Some(v) if v.truthy() => v.js_string(),
        _ => String::new(),
    };
    let size = match get("size") {
        Some(v) if v.truthy() => {
            let s = frontmatter::js_trim(&v.js_string()).to_uppercase();
            if ["S", "M", "L"].contains(&s.as_str()) {
                s
            } else {
                String::new()
            }
        }
        _ => String::new(),
    };
    let created_by = truthy_or_empty("createdBy");
    Ok(Item {
        id: id.to_string(),
        parent: match get("parent") {
            None | Some(Scalar::Null) => None,
            Some(v) => Some(v.js_string()),
        },
        order: text_or("order", "n"),
        title: text_or("title", id),
        status: match get("status") {
            Some(Scalar::Str(s)) => s.clone(),
            _ => "todo".into(),
        },
        flags: list(get("flags")),
        owner: text_or("owner", ""),
        folder: truthy_or_empty("folder"),
        branch: truthy_or_empty("branch"),
        blocked_by: list(get("blockedBy")),
        pr: truthy_or_empty("pr"),
        size,
        created_by: if created_by.is_empty() {
            "user".into()
        } else {
            created_by
        },
        draft: get("draft") == Some(&Scalar::Bool(true)),
        created: truthy_or_empty("created"),
        updated: truthy_or_empty("updated"),
        rev: match get("rev") {
            Some(Scalar::Int(n)) => *n,
            _ => 0,
        },
        body: frontmatter::parse_body(&body),
    })
}

impl Item {
    /// The fields v2 shows, in v2's order: the front matter's, then the body's.
    pub fn public(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("id".into(), json!(self.id));
        m.insert("parent".into(), json!(self.parent));
        m.insert("order".into(), json!(self.order));
        m.insert("title".into(), json!(self.title));
        m.insert("status".into(), json!(self.status));
        m.insert("flags".into(), json!(self.flags));
        m.insert("owner".into(), json!(self.owner));
        m.insert("folder".into(), json!(self.folder));
        m.insert("branch".into(), json!(self.branch));
        m.insert("blockedBy".into(), json!(self.blocked_by));
        m.insert("pr".into(), json!(self.pr));
        m.insert("size".into(), json!(self.size));
        m.insert("createdBy".into(), json!(self.created_by));
        m.insert("draft".into(), json!(self.draft));
        m.insert("created".into(), json!(self.created));
        m.insert("updated".into(), json!(self.updated));
        m.insert("rev".into(), json!(self.rev));
        m.insert("description".into(), json!(self.body.description));
        let criteria: Vec<Value> = self
            .body
            .criteria
            .iter()
            .map(|(text, done)| json!({"text": text, "done": done}))
            .collect();
        m.insert("criteria".into(), Value::Array(criteria));
        m.insert("result".into(), json!(self.body.result));
        m
    }
}

/// The tree: children by parent (an unknown or unreadable parent is the root), sorted by order then
/// id; outline numbers.
pub struct Index {
    pub children: HashMap<String, Vec<String>>,
    pub numbers: HashMap<String, String>,
}

impl Index {
    pub fn children_of(&self, id: &str) -> &[String] {
        self.children.get(id).map_or(&[], Vec::as_slice)
    }
}

fn parent_in<'a>(items: &Items, item: &'a Item, root: &'a str) -> &'a str {
    match &item.parent {
        Some(p) if items.get(p).is_some_and(|e| e.item().is_some()) => p,
        _ => root,
    }
}

pub fn index(items: &Items, root: &str) -> Index {
    let mut children: HashMap<String, Vec<&Item>> = HashMap::new();
    for item in items.values().filter_map(Entry::item) {
        if item.id == root {
            continue;
        }
        children
            .entry(parent_in(items, item, root).to_string())
            .or_default()
            .push(item);
    }
    let children: HashMap<String, Vec<String>> = children
        .into_iter()
        .map(|(k, mut v)| {
            v.sort_by(|x, y| x.order.cmp(&y.order).then_with(|| x.id.cmp(&y.id)));
            (k, v.into_iter().map(|i| i.id.clone()).collect())
        })
        .collect();
    let mut numbers = HashMap::new();
    let mut seen: HashSet<String> = HashSet::from([root.to_string()]);
    fn walk(
        id: &str,
        prefix: &str,
        children: &HashMap<String, Vec<String>>,
        seen: &mut HashSet<String>,
        numbers: &mut HashMap<String, String>,
    ) {
        for (i, child) in children.get(id).into_iter().flatten().enumerate() {
            if !seen.insert(child.clone()) {
                continue;
            }
            let n = if prefix.is_empty() {
                (i + 1).to_string()
            } else {
                format!("{prefix}.{}", i + 1)
            };
            numbers.insert(child.clone(), n.clone());
            walk(child, &n, children, seen, numbers);
        }
    }
    walk(root, "", &children, &mut seen, &mut numbers);
    Index { children, numbers }
}

/// The ancestors of `id`, nearest first, up to the root (included).
pub fn ancestors(items: &Items, id: &str, root: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::from([id.to_string()]);
    let mut at = items.get(id).and_then(Entry::item);
    while let Some(item) = at {
        if item.id == root {
            break;
        }
        let next = parent_in(items, item, root).to_string();
        if !seen.insert(next.clone()) {
            break;
        }
        out.push(next.clone());
        at = items.get(&next).and_then(Entry::item);
    }
    out
}

/// Whether a dependency counts as met under the project's `depsNeed`.
fn satisfied(entry: Option<&Entry>, deps_need: &str) -> bool {
    let Some(item) = entry.and_then(Entry::item) else {
        return false;
    };
    match item.status.as_str() {
        "accepted" | "dropped" => true,
        "done" | "toReview" => deps_need == "done",
        _ => false,
    }
}

/// The ids in `blockedBy` not met yet (an id of no item is not counted).
pub fn blockers(items: &Items, item: &Item, deps_need: &str) -> Vec<String> {
    item.blocked_by
        .iter()
        .filter(|id| {
            items.contains_key(id.as_str()) && !satisfied(items.get(id.as_str()), deps_need)
        })
        .cloned()
        .collect()
}

/// v2's id alphabet: base32 without i, l, o and u.
const ID_ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// v2's `newId`: 6 random characters of [`ID_ALPHABET`], not all digits (a number is an outline
/// number), none of `taken`. Random from the standard library's seeded hasher keys: an id is a
/// name, not a secret.
pub fn new_id(taken: &HashSet<String>) -> String {
    use std::hash::BuildHasher as _;
    loop {
        let bits =
            std::collections::hash_map::RandomState::new().hash_one(std::time::SystemTime::now());
        let id: String = (0..6)
            .map(|i| ID_ALPHABET[((bits >> (i * 8)) & 0xff) as usize % 32] as char)
            .collect();
        if !id.bytes().all(|b| b.is_ascii_digit()) && !taken.contains(&id) {
            return id;
        }
    }
}

/// An order key's letter as v2 reads it (`charCodeAt(i) - 'a'`), or `fallback` past its end.
fn digit(s: &[u32], i: usize, fallback: i64) -> i64 {
    s.get(i)
        .map_or(fallback, |&c| i64::from(c) - i64::from(b'a'))
}

fn letter(d: i64) -> char {
    char::from_u32((i64::from(b'a') + d) as u32).unwrap_or('a')
}

/// v2's `between`: a key that sorts strictly between `a` and `b` (either empty: no bound), or
/// none when `b` is not above `a` or no key of 64 letters fits.
pub fn between(a: &str, b: &str) -> Option<String> {
    if !b.is_empty() && a >= b {
        return None;
    }
    let (ca, cb): (Vec<u32>, Vec<u32>) = (
        a.chars().map(u32::from).collect(),
        b.chars().map(u32::from).collect(),
    );
    let mut out = String::new();
    let mut upper_open = b.is_empty();
    for i in 0..64 {
        let lo = digit(&ca, i, 0);
        let hi = if upper_open { 26 } else { digit(&cb, i, 0) };
        if lo == hi {
            out.push(letter(lo));
            continue;
        }
        let mid = (lo + hi).div_euclid(2);
        if mid > lo {
            out.push(letter(mid));
            return Some(out);
        }
        // hi is lo + 1: keep lo here, and anything after it is below b.
        out.push(letter(lo));
        upper_open = true;
    }
    None
}

/// v2's `spread`: `n` keys spread evenly, for siblings whose keys left no room.
pub fn spread(n: usize) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut prev = String::new();
    let step = std::cmp::max(1, 26 * 26 / (n + 1));
    for i in 0..n {
        let v = step * (i + 1);
        let mut key: String = [letter((v / 26) as i64), letter((v % 26) as i64)]
            .iter()
            .collect();
        if key.ends_with('a') {
            key.pop();
            key.push('b');
        }
        if key <= prev {
            key = between(&prev, "").unwrap_or_else(|| format!("{prev}n"));
        }
        prev = key.clone();
        keys.push(key);
    }
    keys
}

/// v2's `makesCycle`: whether `id` waiting for `blocked_by` would close a loop of dependencies
/// (a file that cannot be read is not followed).
pub fn makes_cycle(items: &Items, id: &str, blocked_by: &[String]) -> bool {
    let mut seen = HashSet::new();
    let mut stack: Vec<String> = blocked_by.to_vec();
    while let Some(at) = stack.pop() {
        if at == id {
            return true;
        }
        if !seen.insert(at.clone()) {
            continue;
        }
        if let Some(item) = items.get(&at).and_then(Entry::item) {
            stack.extend(item.blocked_by.iter().cloned());
        }
    }
    false
}

/// An item's progress (v2's roll-up).
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub complete: bool,
    pub done: u64,
    pub total: u64,
    /// accepted, review (done or to review), running (or reopened), todo.
    pub bar: [u64; 4],
    pub leaves: u64,
    pub need_you: u64,
    pub to_review: u64,
}

impl Progress {
    pub fn to_json(&self) -> Value {
        json!({
            "complete": self.complete,
            "done": self.done,
            "total": self.total,
            "bar": {"accepted": self.bar[0], "review": self.bar[1], "running": self.bar[2], "todo": self.bar[3]},
            "leaves": self.leaves,
            "needYou": self.need_you,
            "toReview": self.to_review,
        })
    }

    /// "3/5 ▰▰▰▱▱"; empty with no children.
    pub fn text(&self) -> String {
        if self.total == 0 {
            return String::new();
        }
        let width = 5usize;
        let filled = ((self.done as f64 / self.total as f64) * width as f64).round() as usize;
        format!(
            "{}/{} {}{}",
            self.done,
            self.total,
            "▰".repeat(filled),
            "▱".repeat(width - filled)
        )
    }
}

/// The progress of every item, from the tree:
/// - complete: every non-dropped child is complete, and the item itself is accepted when it has
///   work of its own (`own_work`); a leaf when accepted;
/// - done / total: complete direct children of the non-dropped, non-draft ones;
/// - bar: the leaves under it by state; need_you, to_review: how many under it.
pub fn rollup(
    items: &Items,
    root: &str,
    own_work: &dyn Fn(&str) -> bool,
    needs_you: &dyn Fn(&str) -> bool,
) -> HashMap<String, Progress> {
    struct Cx<'a> {
        items: &'a Items,
        idx: &'a Index,
        root: &'a str,
        own_work: &'a dyn Fn(&str) -> bool,
        needs_you: &'a dyn Fn(&str) -> bool,
    }
    let idx = index(items, root);
    let mut out: HashMap<String, Progress> = HashMap::new();
    fn visit(
        id: &str,
        seen: &HashSet<String>,
        cx: &Cx<'_>,
        out: &mut HashMap<String, Progress>,
    ) -> Progress {
        let Cx {
            items,
            idx,
            root,
            own_work,
            needs_you,
        } = *cx;
        let item = items.get(id).and_then(Entry::item);
        let live: Vec<&Item> = idx
            .children_of(id)
            .iter()
            .filter_map(|c| items.get(c).and_then(Entry::item))
            .filter(|c| !c.draft && !seen.contains(&c.id) && c.status != "dropped")
            .collect();
        let mut r = Progress {
            total: live.len() as u64,
            ..Progress::default()
        };
        let mut all_complete = true;
        for child in &live {
            let mut s = seen.clone();
            s.insert(child.id.clone());
            let cr = visit(&child.id, &s, cx, out);
            if cr.complete {
                r.done += 1;
            } else {
                all_complete = false;
            }
            for k in 0..4 {
                r.bar[k] += cr.bar[k];
            }
            r.leaves += cr.leaves;
            r.need_you += cr.need_you + u64::from(needs_you(&child.id));
            r.to_review +=
                cr.to_review + u64::from(child.status == "done" || child.status == "toReview");
        }
        let status = item.map_or("todo", |i| i.status.as_str());
        if live.is_empty() {
            r.complete = status == "accepted";
            if item.is_some() && id != root && status != "dropped" {
                r.leaves = 1;
                let k = match status {
                    "accepted" => 0,
                    "done" | "toReview" => 1,
                    "running" | "reopened" => 2,
                    _ => 3,
                };
                r.bar[k] = 1;
            }
            if id == root && status != "accepted" {
                r.complete = false;
            }
        } else {
            r.complete = all_complete && (!own_work(id) || status == "accepted");
        }
        out.insert(id.to_string(), r.clone());
        r
    }
    let cx = Cx {
        items,
        idx: &idx,
        root,
        own_work,
        needs_you,
    };
    visit(root, &HashSet::from([root.to_string()]), &cx, &mut out);
    for id in items.keys() {
        out.entry(id.clone()).or_default();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v2's `between` and `spread` give these (asked of v2's model.js).
    #[test]
    fn order_keys_are_v2s() {
        for (a, b, want) in [
            ("", "", Some("n")),
            ("n", "", Some("t")),
            ("", "n", Some("g")),
            ("a", "b", Some("an")),
            ("b", "c", Some("bn")),
            ("n", "o", Some("nn")),
            ("y", "", Some("z")),
            ("z", "", Some("zn")),
            ("zz", "", Some("zzn")),
            ("t", "y", Some("v")),
            ("an", "b", Some("at")),
            ("n", "n", None),
            ("o", "n", None),
            ("abc", "abd", Some("abcn")),
            ("az", "b", Some("azn")),
            ("zzzz", "", Some("zzzzn")),
        ] {
            assert_eq!(between(a, b).as_deref(), want, "between({a:?}, {b:?})");
        }
        for (n, first, len) in [
            (0, "", 0),
            (1, "nb", 1),
            (2, "ir,ri", 2),
            (3, "gn,nb,tn", 3),
            (5, "ei,iq,my,rg,vo", 5),
            (25, "bb,cb,db,eb,fb,gb,hb,ib", 25),
            (26, "az,by,cx,dw,ev,fu,gt,hs", 26),
            (40, "aq,bg,bw,cm,dc,ds,ei,ey", 40),
            (100, "ag,am,as,ay,be,bk,bq,bw", 100),
            (700, "ab,ac,ad,ae,af,ag,ah,ai", 700),
        ] {
            let keys = spread(n);
            assert_eq!(
                (
                    keys.iter().take(8).cloned().collect::<Vec<_>>().join(","),
                    keys.len()
                ),
                (first.to_string(), len),
                "spread({n})"
            );
            assert!(
                keys.windows(2).all(|w| w[0] < w[1]),
                "spread({n}) is sorted"
            );
        }
        let mut taken = HashSet::new();
        for _ in 0..500 {
            let id = new_id(&taken);
            assert!(
                id.len() == 6 && id.bytes().all(|b| ID_ALPHABET.contains(&b)),
                "{id}"
            );
            assert!(taken.insert(id), "a new id each time");
        }
    }

    fn item(id: &str, parent: Option<&str>, order: &str, status: &str) -> (String, Entry) {
        let mut text = format!("---\nid: {id}\norder: {order}\nstatus: {status}\n");
        if let Some(p) = parent {
            text.push_str(&format!("parent: {p}\n"));
        }
        text.push_str("---\n");
        (id.to_string(), read_item(&text, id, "", ""))
    }

    #[test]
    fn numbers_follow_the_order_keys_and_progress_rolls_up() {
        let items: Items = [
            item("root00", None, "n", "todo"),
            item("bbbbbb", Some("root00"), "t", "accepted"),
            item("aaaaaa", Some("root00"), "n", "todo"),
            item("cccccc", Some("aaaaaa"), "n", "done"),
            item("dddddd", Some("aaaaaa"), "t", "dropped"),
            item("eeeeee", Some("gone00"), "z", "running"),
        ]
        .into_iter()
        .collect();
        let idx = index(&items, "root00");
        assert_eq!(idx.numbers["aaaaaa"], "1");
        assert_eq!(idx.numbers["cccccc"], "1.1");
        assert_eq!(idx.numbers["dddddd"], "1.2");
        assert_eq!(idx.numbers["bbbbbb"], "2");
        // An unknown parent is the root.
        assert_eq!(idx.numbers["eeeeee"], "3");
        let roll = rollup(&items, "root00", &|_| false, &|_| false);
        let root = &roll["root00"];
        assert_eq!((root.done, root.total), (1, 3));
        assert_eq!(root.text(), "1/3 ▰▰▱▱▱");
        assert_eq!(root.bar, [1, 1, 1, 0]);
        assert_eq!(root.to_review, 1);
        assert_eq!(roll["aaaaaa"].text(), "0/1 ▱▱▱▱▱");
        assert_eq!(
            ancestors(&items, "cccccc", "root00"),
            vec!["aaaaaa", "root00"]
        );
    }

    #[test]
    fn an_unreadable_item_says_why() {
        let Entry::Error {
            error, line, code, ..
        } = read_item("---\nid: other\n---\n", "mine00", "f", "items/mine00.md")
        else {
            panic!("read")
        };
        assert_eq!(error, "its id other is not its file name");
        assert_eq!((code, line), ("id_not_file_name", Some(2)));
        let Entry::Error {
            error, line, args, ..
        } = read_item("---\nid: mine00\nstatus: later\n---\n", "mine00", "f", "p")
        else {
            panic!("read")
        };
        assert_eq!(error, "unknown status later");
        assert_eq!(line, Some(3));
        assert_eq!(args["status"], "later");
        assert_eq!(args["valid"].as_array().unwrap().len(), 7);
    }
}
