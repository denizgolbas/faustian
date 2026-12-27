//! The schema files read into one intermediate form (IR) that every generator works from.
//!
//! Only a small, fixed part of JSON Schema 2020-12 is understood; anything else is an error, so a
//! schema can never say something one generator honours and another ignores:
//!
//! - `type`: string, integer, number, boolean, array, object; no type = any value.
//! - string: `maxLength` (UTF-16 units, as JavaScript counts), `enum`, `x-open-enum` (the enum
//!   lists the values known today: the checkers take any string, the Rust type reads another
//!   value as `Unknown`, the TypeScript type is the known values or any string).
//! - integer, number: `minimum`, `maximum`.
//! - array: `items`, `maxItems`, `x-maxJson`.
//! - object: `properties` (order kept: it is the order of checks), `required`,
//!   `additionalProperties: false` (unknown fields are errors; by default they are ignored),
//!   `x-maxJson` (JSON.stringify length), `x-extra` (Rust: keep unknown fields in that map).
//! - `$ref`: `#/$defs/Name` or `<file>#/$defs/Name`, relative to the file.
//! - a union: an object with `x-tag` and `oneOf` of `$ref`s, each def having the tag property as
//!   `{"const": "<value>"}`; the union's own `properties` are on every variant.
//! - `const` only as a union variant's tag. `description` and other `x-` words are kept as notes.
//!
//! `null` is the same as absent for a property (as in v2's ops.js check()).

use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Any,
    Str {
        max: Option<f64>,
        enumv: Option<Vec<String>>,
        /// `x-open-enum`: the values are the ones known today; any other string is valid too.
        open: bool,
    },
    Int {
        min: Option<f64>,
        max: Option<f64>,
    },
    Num {
        min: Option<f64>,
        max: Option<f64>,
    },
    Bool,
    Arr {
        items: Option<Box<Node>>,
        max_items: Option<f64>,
        max_json: Option<f64>,
    },
    Obj(Obj),
    Ref(String),
    /// A union variant's tag: checked by the union before the variant is chosen.
    Tag(String),
    Union(Union),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Obj {
    pub props: Vec<Prop>,
    /// Unknown fields are errors ("unknown argument" at the root of an op's args).
    pub deny: bool,
    pub max_json: Option<f64>,
    /// Rust: unknown fields are kept in a flattened map with this name.
    pub extra: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub name: String,
    pub node: Node,
    pub required: bool,
    /// v2 `cli: true`: a terminal-only argument, left out of the MCP tool.
    pub cli: bool,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Union {
    pub tag: String,
    /// Properties on every variant.
    pub common: Vec<Prop>,
    /// (tag value, def name), in schema order.
    pub variants: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct Def {
    pub name: String,
    pub file: String,
    pub description: String,
    pub node: Node,
    /// `x-event`: the event name this def describes.
    pub event: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Op {
    pub area: String,
    /// The row as written (all fields), for ops.json and the tables.
    pub row: Map<String, Value>,
    pub name: String,
    pub args: Node,
    pub data: Option<Node>,
}

#[derive(Debug, Clone)]
pub struct ErrorCode {
    pub code: String,
    pub word: String,
    pub exit: i64,
    pub meaning: String,
}

/// A client-side state with a CLI word and exit but no hub error behind it (envelope `x-clientCodes`).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientCode {
    pub word: String,
    pub exit: i64,
    pub meaning: String,
}

/// A constant of the wire format (envelope `x-wire`, plan/05-deep §3.1): an integer or a byte string.
#[derive(Debug, Clone, PartialEq)]
pub enum WireValue {
    Int(i64),
    Bytes(Vec<u8>),
}

pub struct Schema {
    pub defs: Vec<Def>,
    pub ops: Vec<Op>,
    pub codes: Vec<ErrorCode>,
    /// The ErrorCodes a hub may close a connection with (`x-byeCodes`), with why.
    pub bye_codes: Vec<(String, String)>,
    pub client_codes: Vec<ClientCode>,
    /// (camelCase name, value), in schema order.
    pub wire: Vec<(String, WireValue)>,
    /// What the wire constants mean.
    pub wire_notes: String,
    pub protocol: i64,
    pub min_protocol: i64,
    pub items_ui: i64,
    /// The light form's limits (chat-items.json x-light), as given.
    pub light: Value,
}

/// The files, in the order their defs are emitted.
const DEF_FILES: &[&str] = &[
    "hub/envelope.json",
    "chat-items.json",
    "hub/events.json",
    "review-ledger.json",
];
const AREAS: &[&str] = &[
    "hub", "chats", "accounts", "projects", "devices", "docker", "machines", "jobs", "browser",
    "changes", "editor", "term",
];

pub fn load(root: &Path) -> Result<Schema, String> {
    let mut defs = Vec::new();
    let mut docs = BTreeMap::new();
    let mut files: Vec<String> = DEF_FILES.iter().map(|s| s.to_string()).collect();
    for area in AREAS {
        files.push(format!("hub/ops/{area}.json"));
    }
    let on_disk = list_json(&root.join("hub/ops"))?;
    for f in &on_disk {
        let rel = format!("hub/ops/{f}");
        if !files.contains(&rel) {
            return Err(format!(
                "schema/{rel}: not a known area (add it to xtask/src/ir.rs AREAS)"
            ));
        }
    }
    for file in &files {
        let text =
            fs::read_to_string(root.join(file)).map_err(|e| format!("schema/{file}: {e}"))?;
        let doc: Value = serde_json::from_str(&text).map_err(|e| format!("schema/{file}: {e}"))?;
        docs.insert(file.clone(), doc);
    }
    for file in &files {
        let doc = &docs[file];
        if let Some(Value::Object(d)) = doc.get("$defs") {
            for (name, schema) in d {
                if defs.iter().any(|x: &Def| &x.name == name) {
                    return Err(format!(
                        "schema/{file}: $defs/{name} is also defined elsewhere (names are global)"
                    ));
                }
                let node = node(schema, file, &format!("{file}#/$defs/{name}"))?;
                defs.push(Def {
                    name: name.clone(),
                    file: file.clone(),
                    description: text_of(schema, "description"),
                    node,
                    event: schema
                        .get("x-event")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                });
            }
        }
    }
    let mut ops = Vec::new();
    for area in AREAS {
        let file = format!("hub/ops/{area}.json");
        let doc = &docs[&file];
        if doc.get("area").and_then(Value::as_str) != Some(area) {
            return Err(format!("schema/{file}: area must be \"{area}\""));
        }
        let rows = doc
            .get("ops")
            .and_then(Value::as_array)
            .ok_or(format!("schema/{file}: no ops"))?;
        for row in rows {
            let row = row
                .as_object()
                .ok_or(format!("schema/{file}: an op is not an object"))?
                .clone();
            let name = row
                .get("name")
                .and_then(Value::as_str)
                .ok_or(format!("schema/{file}: an op has no name"))?
                .to_string();
            check_row(&file, &name, &row)?;
            if ops.iter().any(|o: &Op| o.name == name) {
                return Err(format!("schema/{file}: {name} twice"));
            }
            let at = format!("{file} {name}");
            let args = node(
                row.get("args").ok_or(format!("{at}: no args"))?,
                &file,
                &format!("{at} args"),
            )?;
            match &args {
                Node::Obj(o) if o.deny => {}
                _ => {
                    return Err(format!(
                        "{at}: args must be an object with additionalProperties: false"
                    ));
                }
            }
            let data = match row.get("data") {
                Some(d) => Some(node(d, &file, &format!("{at} data"))?),
                None => None,
            };
            ops.push(Op {
                area: area.to_string(),
                row,
                name,
                args,
                data,
            });
        }
    }
    // Every reference must lead somewhere (union variants are checked in link_unions).
    let names: Vec<String> = defs.iter().map(|d| d.name.clone()).collect();
    let mut problems = Vec::new();
    let mut visit = |n: &Node, at: &str| {
        walk_refs(n, &mut |r| {
            if !names.iter().any(|x| x == r) {
                problems.push(format!("{at}: $ref to unknown def {r}"));
            }
        })
    };
    for d in &defs {
        visit(&d.node, &d.name);
    }
    for o in &ops {
        visit(&o.args, &o.name);
        if let Some(d) = &o.data {
            visit(d, &o.name);
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let env = &docs["hub/envelope.json"];
    let codes_doc = env
        .pointer("/$defs/ErrorCode")
        .ok_or("envelope: no ErrorCode")?;
    let mut codes = Vec::new();
    let table = codes_doc
        .get("x-codes")
        .and_then(Value::as_object)
        .ok_or("ErrorCode: no x-codes")?;
    let listed: Vec<&str> = codes_doc
        .get("enum")
        .and_then(Value::as_array)
        .ok_or("ErrorCode: no enum")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for code in &listed {
        let c = table
            .get(*code)
            .ok_or(format!("ErrorCode {code}: not in x-codes"))?;
        codes.push(ErrorCode {
            code: code.to_string(),
            word: c
                .get("word")
                .and_then(Value::as_str)
                .ok_or(format!("{code}: no word"))?
                .to_string(),
            exit: c
                .get("exit")
                .and_then(Value::as_i64)
                .ok_or(format!("{code}: no exit"))?,
            meaning: text_of(c, "meaning"),
        });
    }
    if table.len() != listed.len() {
        return Err("ErrorCode: x-codes has codes the enum does not list".into());
    }
    let mut bye_codes = Vec::new();
    for (code, why) in env
        .get("x-byeCodes")
        .and_then(Value::as_object)
        .ok_or("envelope: no x-byeCodes")?
    {
        if !codes.iter().any(|c| &c.code == code) {
            return Err(format!("x-byeCodes: {code} is not an ErrorCode"));
        }
        bye_codes.push((code.clone(), why.as_str().unwrap_or_default().to_string()));
    }
    let mut client_codes = Vec::new();
    for (word, c) in env
        .get("x-clientCodes")
        .and_then(Value::as_object)
        .ok_or("envelope: no x-clientCodes")?
    {
        let exit = c
            .get("exit")
            .and_then(Value::as_i64)
            .ok_or(format!("{word}: no exit"))?;
        // A word may name a client state and a hub code (disconnected), but never with two exits.
        if let Some(e) = codes.iter().find(|e| &e.word == word && e.exit != exit) {
            return Err(format!(
                "x-clientCodes: {word} exits {exit}, but {} gives it {}",
                e.code, e.exit
            ));
        }
        client_codes.push(ClientCode {
            word: word.clone(),
            exit,
            meaning: text_of(c, "meaning"),
        });
    }
    let mut wire = Vec::new();
    for (name, v) in env
        .get("x-wire")
        .and_then(Value::as_object)
        .ok_or("envelope: no x-wire")?
    {
        let value = match v {
            Value::Number(n) => WireValue::Int(
                n.as_i64()
                    .filter(|n| *n >= 0)
                    .ok_or(format!("x-wire {name}: not a whole number"))?,
            ),
            Value::String(t) => WireValue::Bytes(t.as_bytes().to_vec()),
            _ => return Err(format!("x-wire {name}: a number or a string")),
        };
        wire.push((name.clone(), value));
    }
    let int = |doc: &Value, key: &str| {
        doc.get(key)
            .and_then(Value::as_i64)
            .ok_or(format!("{key} missing"))
    };
    Ok(Schema {
        defs,
        ops,
        codes,
        bye_codes,
        client_codes,
        wire,
        wire_notes: env
            .get("x-wireNotes")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        protocol: int(env, "x-protocol")?,
        min_protocol: int(env, "x-minProtocol")?,
        items_ui: int(&docs["chat-items.json"], "x-itemsUi")?,
        light: docs["chat-items.json"]
            .get("x-light")
            .cloned()
            .unwrap_or(Value::Null),
    })
}

fn list_json(dir: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let name = e
            .map_err(|e| e.to_string())?
            .file_name()
            .to_string_lossy()
            .to_string();
        if name.ends_with(".json") {
            out.push(name);
        }
    }
    out.sort();
    Ok(out)
}

const OP_FIELDS: &[&str] = &[
    "name",
    "grant",
    "tool",
    "agents",
    "agentsIf",
    "agentGrant",
    "readOnly",
    "destructive",
    "confirm",
    "routable",
    "since",
    "feature",
    "cli",
    "description",
    "args",
    "data",
    "events",
];

fn check_row(file: &str, name: &str, row: &Map<String, Value>) -> Result<(), String> {
    for k in row.keys() {
        if !OP_FIELDS.contains(&k.as_str()) {
            return Err(format!("schema/{file} {name}: unknown op field {k}"));
        }
    }
    let s = |k: &str| row.get(k).and_then(Value::as_str);
    if s("grant").is_none() {
        return Err(format!("schema/{file} {name}: no grant"));
    }
    if !matches!(row.get("agents"), Some(Value::Bool(_))) {
        return Err(format!(
            "schema/{file} {name}: agents must be true or false"
        ));
    }
    match s("since") {
        Some("v2") | Some("v3") => {}
        _ => return Err(format!("schema/{file} {name}: since must be v2 or v3")),
    }
    // ops_coverage (plan/12 §6): every op says how the CLI reaches it.
    let cli = row
        .get("cli")
        .and_then(Value::as_object)
        .ok_or(format!("schema/{file} {name}: no cli block"))?;
    let ok = match (cli.get("path"), cli.get("none"), cli.get("local")) {
        (Some(Value::Array(p)), None, None) => !p.is_empty() && p.iter().all(Value::is_string),
        (None, Some(Value::String(r)), None) => !r.is_empty(),
        (Some(Value::Array(p)), None, Some(Value::Bool(true))) => !p.is_empty(),
        _ => false,
    };
    if !ok || cli.len() > 2 {
        return Err(format!(
            "schema/{file} {name}: cli must be {{path: [words]}}, {{none: reason}} or {{path, local: true}}"
        ));
    }
    Ok(())
}

pub fn text_of(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn num(v: &Value, key: &str, at: &str) -> Result<Option<f64>, String> {
    match v.get(key) {
        None => Ok(None),
        Some(Value::Number(n)) => Ok(n.as_f64()),
        Some(_) => Err(format!("{at}: {key} must be a number")),
    }
}

const NOTE_KEYS: &[&str] = &[
    "description",
    "$comment",
    "title",
    "x-event",
    "x-cli",
    "examples",
    "default",
];

/// One schema object as a node. `at` says where it is, for errors.
pub fn node(v: &Value, file: &str, at: &str) -> Result<Node, String> {
    let o = v
        .as_object()
        .ok_or(format!("{at}: a schema must be an object"))?;
    if let Some(r) = o.get("$ref") {
        let r = r.as_str().ok_or(format!("{at}: $ref must be a string"))?;
        if o.keys()
            .any(|k| k != "$ref" && !NOTE_KEYS.contains(&k.as_str()))
        {
            return Err(format!("{at}: $ref beside other keywords is not supported"));
        }
        let name = r
            .rsplit_once("#/$defs/")
            .map(|(_, n)| n)
            .ok_or(format!("{at}: $ref {r} must point into $defs"))?;
        let _ = file;
        return Ok(Node::Ref(name.to_string()));
    }
    if let Some(c) = o.get("const") {
        let c = c
            .as_str()
            .ok_or(format!("{at}: const must be a string (a union tag)"))?;
        return Ok(Node::Tag(c.to_string()));
    }
    let allowed: &[&str] = match o.get("type").and_then(Value::as_str) {
        Some("string") => &["type", "maxLength", "enum"],
        Some("integer") | Some("number") => &["type", "minimum", "maximum"],
        Some("boolean") => &["type"],
        Some("array") => &["type", "items", "maxItems", "x-maxJson"],
        Some("object") => &[
            "type",
            "properties",
            "required",
            "additionalProperties",
            "x-maxJson",
            "x-extra",
            "x-tag",
            "oneOf",
        ],
        None if o.contains_key("type") => {
            return Err(format!(
                "{at}: type must be one word (null is absent; no type lists)"
            ));
        }
        None => &[],
        Some(t) => return Err(format!("{at}: unsupported type {t}")),
    };
    for k in o.keys() {
        if !allowed.contains(&k.as_str())
            && !NOTE_KEYS.contains(&k.as_str())
            && !k.starts_with("x-")
        {
            return Err(format!(
                "{at}: keyword {k} is not supported here (xtask/src/ir.rs)"
            ));
        }
    }
    Ok(match o.get("type").and_then(Value::as_str) {
        None => Node::Any,
        Some("string") => Node::Str {
            max: num(v, "maxLength", at)?,
            enumv: match o.get("enum") {
                None => None,
                Some(Value::Array(a)) => Some(
                    a.iter()
                        .map(|x| {
                            x.as_str()
                                .map(str::to_string)
                                .ok_or(format!("{at}: enum values must be strings"))
                        })
                        .collect::<Result<_, _>>()?,
                ),
                Some(_) => return Err(format!("{at}: enum must be a list")),
            },
            open: match o.get("x-open-enum") {
                None | Some(Value::Bool(false)) => false,
                Some(Value::Bool(true)) if o.contains_key("enum") => true,
                Some(_) => {
                    return Err(format!(
                        "{at}: x-open-enum must be true or false, beside an enum"
                    ));
                }
            },
        },
        Some("integer") => Node::Int {
            min: num(v, "minimum", at)?,
            max: num(v, "maximum", at)?,
        },
        Some("number") => Node::Num {
            min: num(v, "minimum", at)?,
            max: num(v, "maximum", at)?,
        },
        Some("boolean") => Node::Bool,
        Some("array") => Node::Arr {
            items: match o.get("items") {
                Some(i) => Some(Box::new(node(i, file, &format!("{at}[]"))?)),
                None => None,
            },
            max_items: num(v, "maxItems", at)?,
            max_json: num(v, "x-maxJson", at)?,
        },
        Some(_) => {
            let mut props = Vec::new();
            let required: Vec<&str> = match o.get("required") {
                None => vec![],
                Some(Value::Array(a)) => a
                    .iter()
                    .map(|x| x.as_str().ok_or(format!("{at}: required must list names")))
                    .collect::<Result<_, _>>()?,
                Some(_) => return Err(format!("{at}: required must be a list")),
            };
            if let Some(p) = o.get("properties") {
                for (name, s) in p
                    .as_object()
                    .ok_or(format!("{at}: properties must be an object"))?
                {
                    props.push(Prop {
                        name: name.clone(),
                        node: node(s, file, &format!("{at}.{name}"))?,
                        required: required.contains(&name.as_str()),
                        cli: s.get("x-cli") == Some(&Value::Bool(true)),
                        description: text_of(s, "description"),
                    });
                }
            }
            for r in &required {
                if !props.iter().any(|p| p.name == *r) {
                    return Err(format!("{at}: required {r} is not a property"));
                }
            }
            let deny = match o.get("additionalProperties") {
                None | Some(Value::Bool(true)) => false,
                Some(Value::Bool(false)) => true,
                Some(_) => return Err(format!("{at}: additionalProperties must be true or false")),
            };
            if let Some(tag) = o.get("x-tag") {
                let tag = tag
                    .as_str()
                    .ok_or(format!("{at}: x-tag must be a string"))?
                    .to_string();
                let list = o
                    .get("oneOf")
                    .and_then(Value::as_array)
                    .ok_or(format!("{at}: x-tag needs oneOf"))?;
                let mut variants = Vec::new();
                for (i, v) in list.iter().enumerate() {
                    let Node::Ref(name) = node(v, file, &format!("{at} oneOf[{i}]"))? else {
                        return Err(format!("{at}: oneOf entries must be $refs"));
                    };
                    variants.push((String::new(), name));
                }
                if deny {
                    return Err(format!("{at}: a union cannot deny unknown fields"));
                }
                return Ok(Node::Union(Union {
                    tag,
                    common: props,
                    variants,
                }));
            }
            if o.contains_key("oneOf") {
                return Err(format!("{at}: oneOf needs x-tag"));
            }
            Node::Obj(Obj {
                props,
                deny,
                max_json: num(v, "x-maxJson", at)?,
                extra: o.get("x-extra").and_then(Value::as_str).map(str::to_string),
            })
        }
    })
}

/// Fills in each union variant's tag value from its def (they are read in any order).
pub fn link_unions(s: &mut Schema) -> Result<(), String> {
    let tags: Vec<(String, Vec<(String, String)>)> = s
        .defs
        .iter()
        .filter_map(|d| match &d.node {
            Node::Union(u) => Some((
                d.name.clone(),
                u.variants
                    .iter()
                    .map(|(_, v)| (u.tag.clone(), v.clone()))
                    .collect(),
            )),
            _ => None,
        })
        .collect();
    for (union, variants) in tags {
        let mut values = Vec::new();
        for (tag, variant) in &variants {
            let def = s
                .defs
                .iter()
                .find(|d| &d.name == variant)
                .ok_or(format!("{union}: unknown variant {variant}"))?;
            let value = match &def.node {
                Node::Obj(o) => {
                    o.props
                        .iter()
                        .find(|p| &p.name == tag)
                        .and_then(|p| match &p.node {
                            Node::Tag(v) => Some(v.clone()),
                            _ => None,
                        })
                }
                _ => None,
            }
            .ok_or(format!("{union}: variant {variant} has no {tag} const"))?;
            if values.contains(&value) {
                return Err(format!("{union}: two variants are {value}"));
            }
            values.push(value);
        }
        let d = s.defs.iter_mut().find(|d| d.name == union).expect("listed");
        if let Node::Union(u) = &mut d.node {
            for (i, v) in values.into_iter().enumerate() {
                u.variants[i].0 = v;
            }
        }
    }
    Ok(())
}

pub fn walk_refs(n: &Node, f: &mut dyn FnMut(&str)) {
    match n {
        Node::Ref(r) => f(r),
        Node::Arr { items: Some(i), .. } => walk_refs(i, f),
        Node::Obj(o) => o.props.iter().for_each(|p| walk_refs(&p.node, f)),
        Node::Union(u) => {
            u.common.iter().for_each(|p| walk_refs(&p.node, f));
            u.variants.iter().for_each(|(_, v)| f(v));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::AREAS;

    /// Every op file under schema/hub/ops is an area the generator reads (term: fpbz85), and
    /// every area has its file.
    #[test]
    fn every_op_file_is_a_known_area() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../schema/hub/ops");
        let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| {
                let name = e.unwrap().file_name().to_string_lossy().into_owned();
                name.strip_suffix(".json").map(str::to_string)
            })
            .collect();
        on_disk.sort();
        let mut areas: Vec<String> = AREAS.iter().map(|a| a.to_string()).collect();
        areas.sort();
        assert_eq!(on_disk, areas);
        assert!(AREAS.contains(&"term"));
    }
}
