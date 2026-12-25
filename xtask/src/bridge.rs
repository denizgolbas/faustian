//! `cargo xtask bridge [--check]`: the island bridge v1 (plan/03-ui-stack-deep.md §4.3–4.4) from
//! `schema/island-bridge.json`.
//!
//! The bodies (`$defs`) are read with the same JSON Schema subset as the hub protocol
//! (`ir.rs`), become the same validator tables (`vir.rs`) and are checked by the same code: the
//! Rust checker in `faustian-proto` (`validate::Checker`) and the JavaScript one in `gen_ts.rs`
//! (`CHECKER`). Writes:
//!
//! - `crates/fa-island-proto/src/generated.rs`: constants, the message table, the per-kind
//!   allow-list, type names, body types, `PageToHost`/`HostToPage` enums, the tables;
//! - `islands/shared/bridge-catalogue.js`: the same table and checker for pages and Node tests;
//! - `islands/shared/bridge.d.ts`: TypeScript types of every body and message;
//! - `schema/gen/island-bridge.md`: the tables for people and agents.

use crate::gen_rust::{Emitter, doc, pascal, screaming};
use crate::gen_ts::{CHECKER, strip, ts_props, ts_ty};
use crate::ir::{self, Def, Node};
use crate::vir;
use serde_json::{Map, Value, json};
use std::fmt::Write as _;
use std::path::Path;

const FILE: &str = "island-bridge.json";
const RUST: &str = "crates/fa-island-proto/src/generated.rs";
const JS: &str = "islands/shared/bridge-catalogue.js";
const TS: &str = "islands/shared/bridge.d.ts";
const MD: &str = "schema/gen/island-bridge.md";

/// The files `cargo xtask bridge` owns (the drift check names any it no longer makes).
pub const OUTPUTS: &[&str] = &[RUST, JS, TS, MD];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dir {
    P2h,
    H2p,
    Both,
}

impl Dir {
    fn word(self) -> &'static str {
        match self {
            Dir::P2h => "p2h",
            Dir::H2p => "h2p",
            Dir::Both => "both",
        }
    }
    fn rust(self) -> &'static str {
        match self {
            Dir::P2h => "Dir::PageToHost",
            Dir::H2p => "Dir::HostToPage",
            Dir::Both => "Dir::Both",
        }
    }
    fn page_sends(self) -> bool {
        self != Dir::H2p
    }
    fn host_sends(self) -> bool {
        self != Dir::P2h
    }
}

#[derive(Debug, Clone)]
struct Msg {
    t: String,
    area: String,
    dir: Dir,
    req: bool,
    reply: Option<String>,
    body: String,
    reply_body: Option<String>,
    max_bytes: u64,
    v0: bool,
    description: String,
}

struct Bridge {
    id: String,
    description: String,
    /// `x-bridge`, in file order.
    consts: Vec<(String, u64)>,
    kinds: Vec<(String, Vec<String>)>,
    automation: Vec<(String, String)>,
    codes: Vec<String>,
    msgs: Vec<Msg>,
    defs: Vec<Def>,
}

fn valid_type(t: &str) -> bool {
    let Some((area, name)) = t.split_once('.') else {
        return false;
    };
    t.len() <= 48
        && !area.is_empty()
        && area.bytes().all(|c| c.is_ascii_lowercase())
        && !name.is_empty()
        && name.bytes().all(|c| c.is_ascii_alphabetic())
}

fn strings(v: &Value, at: &str) -> Result<Vec<String>, String> {
    v.as_array()
        .ok_or(format!("{at}: must be a list"))?
        .iter()
        .map(|x| {
            x.as_str()
                .map(str::to_string)
                .ok_or(format!("{at}: must list strings"))
        })
        .collect()
}

fn load(root: &Path) -> Result<Bridge, String> {
    let path = root.join("schema").join(FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("schema/{FILE}: {e}"))?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("schema/{FILE}: {e}"))?;
    parse(&doc)
}

fn parse(doc: &Value) -> Result<Bridge, String> {
    let at = |k: &str| format!("schema/{FILE} {k}");
    let get = |k: &str| doc.get(k).ok_or(format!("{}: missing", at(k)));

    let id = get("$id")?.as_str().unwrap_or_default().to_string();
    let mut consts = Vec::new();
    for (k, v) in get("x-bridge")?
        .as_object()
        .ok_or(at("x-bridge must be an object"))?
    {
        let n = v
            .as_u64()
            .ok_or(format!("{}: {k} must be a whole number", at("x-bridge")))?;
        consts.push((k.clone(), n));
    }
    let need = |name: &str| {
        consts
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| *v)
            .ok_or(format!("{}: {name} missing", at("x-bridge")))
    };
    let version = need("v")?;
    need("proto")?;
    let max_message = need("maxMessage")?;
    need("maxType")?;

    let mut kinds = Vec::new();
    for (k, v) in get("x-kinds")?
        .as_object()
        .ok_or(at("x-kinds must be an object"))?
    {
        if k == "description" {
            continue;
        }
        if k.is_empty() || k.len() > 16 || !k.bytes().all(|c| c.is_ascii_lowercase()) {
            return Err(format!("{}: bad kind {k}", at("x-kinds")));
        }
        let areas = strings(v, &format!("{} {k}", at("x-kinds")))?;
        for a in &areas {
            if a.is_empty() || !a.bytes().all(|c| c.is_ascii_lowercase()) {
                return Err(format!("{}: {k}: bad area {a}", at("x-kinds")));
            }
        }
        if !areas.is_empty() && !areas.iter().any(|a| a == "sys") {
            return Err(format!(
                "{}: {k} has a handler, so it must allow sys",
                at("x-kinds")
            ));
        }
        kinds.push((k.clone(), areas));
    }
    let mut automation = Vec::new();
    for (k, v) in get("x-automationAreas")?
        .as_object()
        .ok_or(at("x-automationAreas must be an object"))?
    {
        if k != "description" {
            automation.push((k.clone(), v.as_str().unwrap_or_default().to_string()));
        }
    }

    // The envelope: what s1-bridge (bridge v0) parses. Checked against it by fa-island-proto's
    // tests; here only that it says what x-bridge says.
    let props = get("properties")?;
    if props.pointer("/v/const").and_then(Value::as_u64) != Some(version) {
        return Err(format!("{}: v.const must be x-bridge.v", at("properties")));
    }
    if props.pointer("/t/maxLength").and_then(Value::as_u64) != Some(need("maxType")?) {
        return Err(format!(
            "{}: t.maxLength must be x-bridge.maxType",
            at("properties")
        ));
    }
    if doc.get("additionalProperties") != Some(&Value::Bool(false)) {
        return Err(at(
            "the envelope must deny unknown fields (the island id is never in a message)",
        ));
    }
    let codes = strings(
        props
            .pointer("/err/properties/code/enum")
            .ok_or(at("properties.err.properties.code.enum missing"))?,
        &at("err.code.enum"),
    )?;

    // Bodies.
    let mut defs = Vec::new();
    for (name, s) in get("$defs")?
        .as_object()
        .ok_or(at("$defs must be an object"))?
    {
        let node = ir::node(s, FILE, &format!("{FILE}#/$defs/{name}"))?;
        if matches!(node, Node::Union(_)) {
            return Err(format!(
                "{FILE}#/$defs/{name}: unions are not used in bridge bodies"
            ));
        }
        defs.push(Def {
            name: name.clone(),
            file: FILE.into(),
            description: ir::text_of(s, "description"),
            node,
            event: None,
        });
    }
    let names: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
    let mut problems = Vec::new();
    for d in &defs {
        ir::walk_refs(&d.node, &mut |r| {
            if !names.contains(&r) {
                problems.push(format!("$defs/{}: $ref to unknown def {r}", d.name));
            }
        });
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }

    // Messages.
    let mut msgs: Vec<Msg> = Vec::new();
    for row in get("x-messages")?
        .as_array()
        .ok_or(at("x-messages must be a list"))?
    {
        let o = row.as_object().ok_or(at("a message must be an object"))?;
        for k in o.keys() {
            if ![
                "t",
                "dir",
                "req",
                "reply",
                "body",
                "replyBody",
                "maxBytes",
                "v0",
                "description",
            ]
            .contains(&k.as_str())
            {
                return Err(format!("{}: unknown key {k}", at("x-messages")));
            }
        }
        let s = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
        let t = s("t").ok_or(at("a message has no t"))?;
        let here = format!("{} {t}", at("x-messages"));
        if !valid_type(&t) {
            return Err(format!("{here}: not <area>.<name>"));
        }
        if msgs.iter().any(|m| m.t == t) {
            return Err(format!("{here}: twice"));
        }
        let dir = match s("dir").as_deref() {
            Some("p2h") => Dir::P2h,
            Some("h2p") => Dir::H2p,
            Some("both") => Dir::Both,
            _ => return Err(format!("{here}: dir must be p2h, h2p or both")),
        };
        let req = o.get("req") == Some(&Value::Bool(true));
        let body = s("body").ok_or(format!("{here}: no body"))?;
        let reply_body = s("replyBody");
        let reply = s("reply");
        for b in std::iter::once(&body).chain(reply_body.iter()) {
            if !names.contains(&b.as_str()) {
                return Err(format!("{here}: body {b} is not a def"));
            }
        }
        if !req && (reply.is_some() || reply_body.is_some()) {
            return Err(format!("{here}: only a request has a reply"));
        }
        if dir == Dir::Both && req {
            return Err(format!("{here}: a request goes one way"));
        }
        let max_bytes = o
            .get("maxBytes")
            .and_then(Value::as_u64)
            .unwrap_or(max_message);
        if dir.page_sends() && max_bytes > max_message {
            return Err(format!(
                "{here}: a page message cannot be larger than maxMessage (the host checks size before parsing)"
            ));
        }
        msgs.push(Msg {
            area: t
                .split_once('.')
                .map(|(a, _)| a.to_string())
                .unwrap_or_default(),
            t,
            dir,
            req,
            reply,
            body,
            reply_body,
            max_bytes,
            v0: o.get("v0") == Some(&Value::Bool(true)),
            description: s("description").unwrap_or_default(),
        });
    }
    // A reply named by type must be a host message whose body is the reply's.
    for m in &msgs {
        if let Some(r) = &m.reply {
            let Some(target) = msgs.iter().find(|x| &x.t == r) else {
                return Err(format!("x-messages {}: reply {r} is not a message", m.t));
            };
            let sender_ok = if m.dir.page_sends() {
                target.dir.host_sends()
            } else {
                target.dir.page_sends()
            };
            if !sender_ok || m.reply_body.is_some() {
                return Err(format!(
                    "x-messages {}: reply {r} must go the other way and replyBody must be left out",
                    m.t
                ));
            }
        }
    }
    // Every area a page may send must be allowed for some kind, or nothing could ever send it.
    let allowed: Vec<&str> = kinds
        .iter()
        .flat_map(|(_, a)| a.iter().map(String::as_str))
        .collect();
    for m in msgs.iter().filter(|m| m.dir.page_sends()) {
        if !allowed.contains(&m.area.as_str()) {
            return Err(format!(
                "x-messages {}: no kind allows the area {}",
                m.t, m.area
            ));
        }
    }
    for (a, _) in &automation {
        if !msgs.iter().any(|m| &m.area == a) {
            return Err(format!("x-automationAreas: {a} has no messages"));
        }
    }
    Ok(Bridge {
        id,
        description: ir::text_of(doc, "description"),
        consts,
        kinds,
        automation,
        codes,
        msgs,
        defs,
    })
}

fn tables(b: &Bridge) -> String {
    let mut defs = Map::new();
    for d in &b.defs {
        defs.insert(d.name.clone(), vir::node(&d.node));
    }
    serde_json::to_string(&json!({ "defs": defs })).expect("tables")
}

/// The body a message's `b` is checked as when it is absent: `{}` for an object body (so its
/// required fields are reported), nothing for any other.
fn object_body(b: &Bridge, def: &str) -> bool {
    b.defs
        .iter()
        .find(|d| d.name == def)
        .is_some_and(|d| matches!(d.node, Node::Obj(_)))
}

const HEADER_RS: &str =
    "// Generated by `cargo xtask bridge` from schema/island-bridge.json: do not edit.\n";
const HEADER_JS: &str =
    "// Generated by `cargo xtask bridge` from schema/island-bridge.json: do not edit.\n";

fn opt(v: &Option<String>) -> String {
    match v {
        Some(s) => format!("Some({s:?})"),
        None => "None".into(),
    }
}

fn rust(b: &Bridge, tables: &str) -> Result<String, String> {
    let mut o = String::from(HEADER_RS);
    let _ = writeln!(
        o,
        "//! The island bridge `{}` (plan/03-ui-stack-deep.md §4.3–4.4): constants, the message table,\n//! the per-kind allow-list, body types and the validator tables. The checks that use them are\n//! in `lib.rs`.\n",
        b.id
    );
    let notes: &[(&str, &str)] = &[
        ("v", "The envelope's major version (`v`)."),
        ("proto", "The protocol a page names in `sys.hello.proto`."),
        (
            "maxMessage",
            "Bytes per message, checked before any JSON work.",
        ),
        ("maxChatUpdate", "Bytes of one host → page `chat.update`."),
        (
            "chatUpdateChunkItems",
            "Items per chunk when a `chat.update` is split.",
        ),
        (
            "ratePerSecond",
            "Page → host messages per second per island.",
        ),
        ("maxType", "Bytes of `t`."),
        ("maxErrMsg", "Characters of `err.msg`."),
        ("logPerSecond", "`sys.log` messages per second per island."),
    ];
    for (k, v) in &b.consts {
        let note = notes.iter().find(|(n, _)| n == k).map_or("", |(_, d)| *d);
        if !note.is_empty() {
            let _ = writeln!(o, "/// {note}");
        }
        let ty = if *v <= 255 && (k == "v" || k == "proto") {
            "u8"
        } else {
            "usize"
        };
        let name = if k == "v" {
            "VERSION".to_string()
        } else {
            screaming(k)
        };
        let _ = writeln!(o, "pub const {name}: {ty} = {v};");
    }
    let _ = writeln!(
        o,
        "\n/// `err.code` values, in schema order.\npub const ERROR_CODES: &[&str] = &[{}];",
        b.codes
            .iter()
            .map(|c| format!("{c:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    o.push_str("\n/// Who sends a message.\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum Dir {\n    PageToHost,\n    HostToPage,\n    Both,\n}\n\nimpl Dir {\n    pub fn page_sends(self) -> bool {\n        self != Dir::HostToPage\n    }\n    pub fn host_sends(self) -> bool {\n        self != Dir::PageToHost\n    }\n}\n\n/// One row of `x-messages`.\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct Message {\n    pub t: &'static str,\n    pub area: &'static str,\n    pub dir: Dir,\n    /// A request: it carries `id` and gets a reply with `re`.\n    pub req: bool,\n    /// The reply's own type when it is not the request's (`sys.hello` → `sys.init`).\n    pub reply: Option<&'static str>,\n    /// The def its body is checked as.\n    pub body: &'static str,\n    /// The def an `ok` reply's body is checked as.\n    pub reply_body: Option<&'static str>,\n    /// The largest message of this type, in bytes.\n    pub max_bytes: usize,\n    /// Bridge v0 (s1-bridge) already had it.\n    pub v0: bool,\n    /// Its body is an object: an absent `b` is checked as `{}`.\n    pub object_body: bool,\n    /// The same for an `ok` reply's body.\n    pub reply_object_body: bool,\n    pub description: &'static str,\n}\n\n/// Every message, in schema order.\npub const MESSAGES: &[Message] = &[\n");
    for m in &b.msgs {
        let _ = writeln!(
            o,
            "    Message {{ t: {:?}, area: {:?}, dir: {}, req: {}, reply: {}, body: {:?}, reply_body: {}, max_bytes: {}, v0: {}, object_body: {}, reply_object_body: {}, description: {:?} }},",
            m.t,
            m.area,
            m.dir.rust(),
            m.req,
            opt(&m.reply),
            m.body,
            opt(&m.reply_body),
            m.max_bytes,
            m.v0,
            object_body(b, &m.body),
            m.reply_body.as_deref().is_some_and(|r| object_body(b, r)),
            m.description
        );
    }
    o.push_str("];\n\n/// The per-kind allow-list: the areas a page of each kind may send (`x-kinds`). A kind with\n/// no areas has no handler at all.\npub const KINDS: &[(&str, &[&str])] = &[\n");
    for (k, areas) in &b.kinds {
        let _ = writeln!(
            o,
            "    ({k:?}, &[{}]),",
            areas
                .iter()
                .map(|a| format!("{a:?}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    o.push_str("];\n\n/// Areas that exist only in automation builds (`sys.init.test`), whatever a kind allows.\npub const AUTOMATION_AREAS: &[&str] = &[");
    o.push_str(
        &b.automation
            .iter()
            .map(|(a, _)| format!("{a:?}"))
            .collect::<Vec<_>>()
            .join(", "),
    );
    o.push_str("];\n\n/// Every message type as a constant.\npub mod t {\n");
    for m in &b.msgs {
        let _ = writeln!(
            o,
            "    pub const {}: &str = {:?};",
            screaming(&pascal(&m.t)),
            m.t
        );
    }
    o.push_str("}\n\n");
    let _ = writeln!(
        o,
        "/// The validator tables of every body (`xtask/src/vir.rs`), read by\n/// `faustian_proto::validate::Checker`.\npub const TABLES: &str = {tables:?};\n"
    );
    // Body types.
    o.push_str("/// Every body as a type. Unknown fields are ignored when reading (changes inside v 1 are\n/// additive); an unknown enum value reads as `Unknown`.\npub mod body {\n    use serde::{Deserialize, Serialize};\n");
    let mut e = Emitter::for_defs(&b.defs);
    let mut types = String::new();
    for d in &b.defs {
        types.push('\n');
        types.push_str(&e.def(&d.name, &d.description, &d.node)?);
        types.push_str(&e.take_extra());
    }
    for line in types.lines() {
        if line.is_empty() {
            o.push('\n');
        } else {
            let _ = writeln!(o, "    {line}");
        }
    }
    o.push_str("}\n");
    // The two message enums.
    for (name, sends, what) in [
        (
            "PageToHost",
            Dir::page_sends as fn(Dir) -> bool,
            "a page sends",
        ),
        (
            "HostToPage",
            Dir::host_sends as fn(Dir) -> bool,
            "the host sends",
        ),
    ] {
        let rows: Vec<&Msg> = b.msgs.iter().filter(|m| sends(m.dir)).collect();
        let _ = writeln!(
            o,
            "\n/// Every message {what}, with its body (replies are not here: their body is the request's\n/// `reply_body`).\n#[derive(Debug, Clone, PartialEq)]\npub enum {name} {{"
        );
        for m in &rows {
            let mut d = String::new();
            doc(&mut d, "    ", &format!("`{}`.", m.t));
            o.push_str(&d);
            let _ = writeln!(o, "    {}(body::{}),", pascal(&m.t), m.body);
        }
        let _ = writeln!(o, "}}\n\nimpl {name} {{");
        o.push_str("    /// Reads body `b` of a message of type `t`: `None` when this side never receives `t`.\n    /// An absent `b` reads as `{}` for an object body and as `null` otherwise.\n    pub fn decode(t: &str, b: Option<serde_json::Value>) -> Option<Result<Self, serde_json::Error>> {\n        Some(match t {\n");
        for m in &rows {
            let absent = if object_body(b, &m.body) {
                "serde_json::Value::Object(serde_json::Map::new())"
            } else {
                "serde_json::Value::Null"
            };
            let _ = writeln!(
                o,
                "            {:?} => serde_json::from_value(b.unwrap_or_else(|| {absent})).map(Self::{}),",
                m.t,
                pascal(&m.t)
            );
        }
        o.push_str("            _ => return None,\n        })\n    }\n\n    /// The message's type.\n    pub fn t(&self) -> &'static str {\n        match self {\n");
        for m in &rows {
            let _ = writeln!(o, "            Self::{}(_) => {:?},", pascal(&m.t), m.t);
        }
        o.push_str("        }\n    }\n\n    /// The body as JSON.\n    pub fn body(&self) -> serde_json::Value {\n        match self {\n");
        for m in &rows {
            let _ = writeln!(
                o,
                "            Self::{}(b) => serde_json::to_value(b).expect(\"a body serializes\"),",
                pascal(&m.t)
            );
        }
        o.push_str("        }\n    }\n}\n");
    }
    Ok(o)
}

/// The page/host checks, written once for JavaScript. The Rust twin is
/// `fa-island-proto/src/lib.rs`; the golden cases hold both to the same verdicts.
const JS_CHECKS: &str = r#"
const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);

/** The body `b` is checked as: an absent `b` is `{}` for an object body. */
function bodyOf(row, b) {
  if (b === undefined || b === null) { return row.objectBody ? {} : null; }
  return b;
}

function areaAllowed(kind, area, automation) {
  if (!has(KINDS, kind)) { return false; }
  if (AUTOMATION_AREAS.includes(area) && !automation) { return false; }
  return KINDS[kind].includes(area);
}

/**
 * The verdict on a page → host envelope `msg` (already parsed, version and shape checked by the
 * session) from an island of `kind`: 'ok', 'denied', 'unknown_type' or 'bad_body: <why>'.
 * Order: the kind's allow-list, the type, request or not, the body.
 */
function checkPage(kind, automation, msg) {
  const area = msg.t.split('.')[0];
  if (!areaAllowed(kind, area, automation)) { return 'denied'; }
  const row = has(MESSAGES, msg.t) ? MESSAGES[msg.t] : undefined;
  if (msg.re !== undefined) {
    // A reply to a host request: its type is the request's.
    if (!row || row.dir === 'p2h' || !row.req) { return 'unknown_type'; }
    if (msg.ok !== true || !row.replyBody) { return 'ok'; }
    const e = validate(row.replyBody, bodyOf({ objectBody: row.replyObjectBody }, msg.b));
    return e ? `bad_body: ${e}` : 'ok';
  }
  if (!row || row.dir === 'h2p') { return 'unknown_type'; }
  if ((msg.id !== undefined) !== row.req) { return 'bad_body: request or event used the wrong way'; }
  const e = validate(row.body, bodyOf(row, msg.b));
  return e ? `bad_body: ${e}` : 'ok';
}

/** The same for a host → page envelope: what the host may send. */
function checkHost(msg) {
  const row = has(MESSAGES, msg.t) ? MESSAGES[msg.t] : undefined;
  if (msg.re !== undefined) {
    if (!row || row.dir === 'h2p' || !row.req) { return 'unknown_type'; }
    if (msg.ok !== true) { return 'ok'; }
    if (row.reply) {
      return 'bad_body: the reply to ' + msg.t + ' is ' + row.reply;
    }
    if (!row.replyBody) { return 'ok'; }
    const e = validate(row.replyBody, bodyOf({ objectBody: row.replyObjectBody }, msg.b));
    return e ? `bad_body: ${e}` : 'ok';
  }
  if (!row || row.dir === 'p2h') {
    // A typed reply (sys.init) travels with re; on its own it is not a host message.
    return 'unknown_type';
  }
  if ((msg.id !== undefined) !== row.req) { return 'bad_body: request or event used the wrong way'; }
  const e = validate(row.body, bodyOf(row, msg.b));
  return e ? `bad_body: ${e}` : 'ok';
}
"#;

fn js(b: &Bridge, tables: &str) -> String {
    let mut o = String::from(HEADER_JS);
    o.push_str("// The island bridge v1 catalogue and checker, for pages (served at /shared/bridge-catalogue.js)\n// and for Node tests. The body checker is the hub protocol's (xtask/src/gen_ts.rs CHECKER).\n'use strict';\n(function (g) {\n");
    let consts: Map<String, Value> = b
        .consts
        .iter()
        .map(|(k, v)| (k.clone(), json!(v)))
        .collect();
    let _ = writeln!(
        o,
        "const BRIDGE = {};",
        serde_json::to_string(&consts).expect("consts")
    );
    let kinds: Map<String, Value> = b.kinds.iter().map(|(k, a)| (k.clone(), json!(a))).collect();
    let _ = writeln!(
        o,
        "const KINDS = {};",
        serde_json::to_string(&kinds).expect("kinds")
    );
    let _ = writeln!(
        o,
        "const AUTOMATION_AREAS = {};",
        serde_json::to_string(&b.automation.iter().map(|(a, _)| a).collect::<Vec<_>>())
            .expect("areas")
    );
    let _ = writeln!(
        o,
        "const ERROR_CODES = {};",
        serde_json::to_string(&b.codes).expect("codes")
    );
    o.push_str("const MESSAGES = {\n");
    for m in &b.msgs {
        let mut row = Map::new();
        row.insert("dir".into(), json!(m.dir.word()));
        row.insert("req".into(), json!(m.req));
        row.insert("body".into(), json!(m.body));
        row.insert("objectBody".into(), json!(object_body(b, &m.body)));
        if let Some(r) = &m.reply {
            row.insert("reply".into(), json!(r));
        }
        if let Some(r) = &m.reply_body {
            row.insert("replyBody".into(), json!(r));
            row.insert("replyObjectBody".into(), json!(object_body(b, r)));
        }
        row.insert("maxBytes".into(), json!(m.max_bytes));
        if m.v0 {
            row.insert("v0".into(), json!(true));
        }
        let _ = writeln!(
            o,
            "  {:?}: {},",
            m.t,
            serde_json::to_string(&Value::Object(row)).expect("row")
        );
    }
    o.push_str("};\n");
    // The hub checker reads TABLES.defs (and TABLES.ops, empty here).
    let mut t: Value = serde_json::from_str(tables).expect("tables");
    t["ops"] = json!({});
    let _ = writeln!(
        o,
        "const TABLES = {};",
        serde_json::to_string(&t).expect("tables")
    );
    o.push_str(&strip(CHECKER, false));
    o.push_str(JS_CHECKS);
    o.push_str("\nconst api = Object.freeze({ BRIDGE, KINDS, AUTOMATION_AREAS, ERROR_CODES, MESSAGES, TABLES, validate, checkPage, checkHost });\nif (typeof module === 'object' && module && module.exports) {\n  module.exports = api;\n} else {\n  Object.defineProperty(g, 'faustianBridgeCatalogue', { value: api });\n}\n})(globalThis);\n");
    o
}

fn ts(b: &Bridge) -> Result<String, String> {
    let mut o = String::from(HEADER_JS);
    o.push_str("// Types of the island bridge v1 for page code. Unknown fields may come and are to be ignored.\n\n");
    let _ = writeln!(
        o,
        "export type ErrorCode = {};",
        b.codes
            .iter()
            .map(|c| format!("{c:?}"))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let _ = writeln!(
        o,
        "export type Kind = {};",
        b.kinds
            .iter()
            .map(|(k, _)| format!("{k:?}"))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    o.push_str("\n/** The envelope (plan/03 §4.3). The island id is never in it. */\nexport interface Envelope<T extends string = string, B = unknown> {\n  v: 1;\n  t: T;\n  id?: number;\n  re?: number;\n  ok?: boolean;\n  err?: { code: ErrorCode; msg?: string };\n  b?: B;\n}\n\n");
    for d in &b.defs {
        if !d.description.is_empty() {
            let _ = writeln!(o, "/** {} */", d.description.replace("*/", "* /"));
        }
        match &d.node {
            Node::Obj(ob) if !ob.props.is_empty() => {
                let _ = writeln!(o, "export interface {} {{", d.name);
                o.push_str(&ts_props(&ob.props, "  ", None)?);
                o.push_str("}\n");
            }
            other => {
                let _ = writeln!(o, "export type {} = {};", d.name, ts_ty(other, "")?);
            }
        }
    }
    for (name, sends) in [
        ("PageToHost", Dir::page_sends as fn(Dir) -> bool),
        ("HostToPage", Dir::host_sends as fn(Dir) -> bool),
    ] {
        let _ = writeln!(
            o,
            "\n/** Each message's body, by type. */\nexport interface {name} {{"
        );
        for m in b.msgs.iter().filter(|m| sends(m.dir)) {
            let _ = writeln!(o, "  {:?}: {};", m.t, m.body);
        }
        o.push_str("}\n");
    }
    o.push_str(
        "\n/** The body of an `ok` reply, by request type. */\nexport interface Replies {\n",
    );
    for m in b.msgs.iter().filter(|m| m.req) {
        let body = match (&m.reply, &m.reply_body) {
            (Some(r), _) => b
                .msgs
                .iter()
                .find(|x| &x.t == r)
                .map(|x| x.body.clone())
                .unwrap_or_default(),
            (None, Some(rb)) => rb.clone(),
            (None, None) => "unknown".into(),
        };
        let _ = writeln!(o, "  {:?}: {body};", m.t);
    }
    o.push_str("}\n");
    Ok(o)
}

fn markdown(b: &Bridge) -> String {
    let mut o = String::from(
        "<!-- Generated by `cargo xtask bridge` from schema/island-bridge.json: do not edit. -->\n\n",
    );
    let _ = writeln!(o, "# Island bridge `{}`\n\n{}\n", b.id, b.description);
    o.push_str("## Constants\n\n| Name | Value |\n|---|---|\n");
    for (k, v) in &b.consts {
        let _ = writeln!(o, "| `{k}` | {v} |");
    }
    o.push_str("\n## Who may send what\n\n| Kind | Areas a page may send |\n|---|---|\n");
    for (k, a) in &b.kinds {
        let list = if a.is_empty() {
            "none: no handler".to_string()
        } else {
            a.iter()
                .map(|x| format!("`{x}`"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let _ = writeln!(o, "| `{k}` | {list} |");
    }
    o.push_str("\nAutomation builds only: ");
    o.push_str(
        &b.automation
            .iter()
            .map(|(a, why)| format!("`{a}` ({why})"))
            .collect::<Vec<_>>()
            .join(", "),
    );
    o.push_str(".\n\n## Messages\n\n| t | Dir | Req | Body | Reply | Max bytes | v0 | Notes |\n|---|---|---|---|---|---|---|---|\n");
    for m in &b.msgs {
        let reply = match (&m.reply, &m.reply_body) {
            (Some(r), _) => format!("`{r}`"),
            (None, Some(rb)) => format!("`{rb}`"),
            _ => String::new(),
        };
        let _ = writeln!(
            o,
            "| `{}` | {} | {} | `{}` | {} | {} | {} | {} |",
            m.t,
            m.dir.word(),
            if m.req { "yes" } else { "" },
            m.body,
            reply,
            m.max_bytes,
            if m.v0 { "yes" } else { "" },
            m.description.replace('|', "\\|")
        );
    }
    o
}

/// Every file `cargo xtask bridge` writes, as (path from the repository root, contents).
pub fn generate(root: &Path) -> Result<Vec<(String, String)>, String> {
    let b = load(root)?;
    let tables = tables(&b);
    Ok(vec![
        (RUST.into(), rust(&b, &tables)?),
        (JS.into(), js(&b, &tables)),
        (TS.into(), ts(&b)?),
        (MD.into(), markdown(&b)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Value {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let text = std::fs::read_to_string(root.join("schema").join(FILE)).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn row(doc: &mut Value, t: &str) -> usize {
        doc["x-messages"]
            .as_array()
            .unwrap()
            .iter()
            .position(|m| m["t"] == t)
            .unwrap_or_else(|| panic!("no row {t}"))
    }

    #[test]
    fn the_schema_loads_and_generates() {
        let b = parse(&schema()).unwrap();
        assert!(b.msgs.len() >= 60);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let files = generate(&root).unwrap();
        let names: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, OUTPUTS);
    }

    #[test]
    fn broken_schemas_are_refused() {
        type Break = fn(&mut Value);
        let cases: &[(&str, Break, &str)] = &[
            (
                "type twice",
                |d| {
                    let first = d["x-messages"][0].clone();
                    d["x-messages"].as_array_mut().unwrap().push(first);
                },
                "twice",
            ),
            (
                "bad type name",
                |d| {
                    let i = row(d, "sys.hello");
                    d["x-messages"][i]["t"] = "Sys.Hello".into();
                },
                "not <area>.<name>",
            ),
            (
                "bad direction",
                |d| {
                    let i = row(d, "sys.hello");
                    d["x-messages"][i]["dir"] = "sideways".into();
                },
                "dir must be",
            ),
            (
                "unknown key",
                |d| {
                    let i = row(d, "sys.hello");
                    d["x-messages"][i]["extra"] = true.into();
                },
                "unknown key",
            ),
            (
                "body not a def",
                |d| {
                    let i = row(d, "sys.hello");
                    d["x-messages"][i]["body"] = "NoSuchDef".into();
                },
                "is not a def",
            ),
            (
                "reply not a message",
                |d| {
                    let i = row(d, "sys.hello");
                    d["x-messages"][i]["reply"] = "sys.nothing".into();
                },
                "is not a message",
            ),
            (
                "bad area in a kind",
                |d| {
                    d["x-kinds"]["chat"]
                        .as_array_mut()
                        .unwrap()
                        .push("Bad Area".into());
                },
                "bad area",
            ),
            (
                "missing constant",
                |d| {
                    d["x-bridge"].as_object_mut().unwrap().remove("maxMessage");
                },
                "maxMessage missing",
            ),
        ];
        for (what, f, words) in cases {
            let mut doc = schema();
            f(&mut doc);
            match parse(&doc) {
                Ok(_) => panic!("{what}: accepted"),
                Err(e) => assert!(e.contains(words), "{what}: {e}"),
            }
        }
    }
}
