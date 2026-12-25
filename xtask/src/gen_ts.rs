//! schema/gen/proto.js (the hub's validators and a v2-shaped op table) and
//! schema/gen/protocol.ts (the phone's types and the same validators).
//!
//! The checker is one template written with TypeScript types; the JavaScript file is the same
//! text with the types left out: every TypeScript-only spot is `«…»`, kept for TS and dropped for
//! JS. The golden cases (schema/tests/golden.json) run against both files and the Rust crate.

use crate::gen_rust::pascal;
use crate::ir::{Node, Prop, Schema, WireValue};
use crate::vir::Tables;
use serde_json::{Map, Value, json};
use std::fmt::Write as _;

/// The checker. `«…»` holds TypeScript-only text.
pub(crate) const CHECKER: &str = r#"
const hasOwn = (o«: object», k«: string»)«: boolean» => Object.prototype.hasOwnProperty.call(o, k);
const isObject = (v«: unknown»)«: v is Record<string, unknown>» => v !== null && typeof v === 'object' && !Array.isArray(v);
const join = (path«: string», name«: string»)«: string» => (path.endsWith(':') ? `${path} ${name}` : `${path}.${name}`);

function checkProps(props«: Prop[]», v«: Record<string, unknown>», path«: string»)«: string» {
  for (const [name, node, required] of props) {
    const x = hasOwn(v, name) ? v[name] : undefined;
    if (x === undefined || x === null) {
      if (required) { return `${join(path, name)} is required`; }
      continue;
    }
    const e = checkNode(node, x, join(path, name));
    if (e) { return e; }
  }
  return '';
}

/** '' when `v` fits `node`, else the first problem (the same text in Rust, JS and TS). */
function checkNode(node«: Node», v«: unknown», path«: string»)«: string» {
  switch (node.t) {
    case 'any': return '';
    case 'ref': return checkNode(TABLES.defs[node.to], v, path);
    case 'tag': return v === node.v ? '' : `${path} must be ${JSON.stringify(node.v)}`;
    case 'bool': return typeof v === 'boolean' ? '' : `${path} must be a boolean`;
    case 'str':
      if (typeof v !== 'string') { return `${path} must be a string`; }
      if (node.max !== undefined && v.length > node.max) { return `${path} is too long`; }
      if (node.enum && !node.enum.includes(v)) { return `${path} must be one of: ${node.enum.join(', ')}`; }
      return '';
    case 'int':
    case 'num':
      if (node.t === 'int' ? !Number.isInteger(v) : typeof v !== 'number') { return `${path} must be ${node.t === 'int' ? 'a whole number' : 'a number'}`; }
      if (node.min !== undefined && (v« as number») < node.min) { return `${path} must be at least ${node.min}`; }
      if (node.max !== undefined && (v« as number») > node.max) { return `${path} must be at most ${node.max}`; }
      return '';
    case 'arr': {
      if (!Array.isArray(v)) { return `${path} must be a list`; }
      if (node.maxItems !== undefined && v.length > node.maxItems) { return `${path} has more than ${node.maxItems} entries`; }
      if (node.maxJson !== undefined && JSON.stringify(v).length > node.maxJson) { return `${path} is too long`; }
      if (node.items) {
        for (let i = 0; i < v.length; i++) {
          const e = checkNode(node.items, v[i], `${path}[${i}]`);
          if (e) { return e; }
        }
      }
      return '';
    }
    case 'obj': {
      if (!isObject(v)) { return `${path} must be an object`; }
      if (node.maxJson !== undefined && JSON.stringify(v).length > node.maxJson) { return `${path} is too long`; }
      const e = checkProps(node.props, v, path);
      if (e) { return e; }
      if (node.deny) {
        for (const k of Object.keys(v)) {
          if (!node.props.some((p) => p[0] === k)) { return path.endsWith(':') ? `${path} unknown argument ${k}` : `${path}: unknown field ${k}`; }
        }
      }
      return '';
    }
    case 'union': {
      if (!isObject(v)) { return `${path} must be an object`; }
      const e = checkProps(node.props, v, path);
      if (e) { return e; }
      const tag = hasOwn(v, node.tag) ? v[node.tag] : undefined;
      const at = join(path, node.tag);
      if (tag === undefined || tag === null) { return `${at} is required`; }
      if (typeof tag !== 'string') { return `${at} must be a string`; }
      if (!hasOwn(node.variants, tag)) { return `${at} is not a known kind`; }
      return checkNode(TABLES.defs[node.variants[tag]], v, path);
    }
  }
  return `${path}: unknown schema node`;
}

/**
 * What is wrong with `args` for the op `op`, or '' when nothing is. The text is v2's
 * (link/ops.js check()): "chat.read: chat is required", "...: unknown argument x".
 */
«export »function checkArgs(op«: string», args«?: unknown»)«: string» {
  if (!hasOwn(TABLES.ops, op)) { return `unknown operation: ${op}`; }
  return checkNode(TABLES.ops[op].args, args === undefined || args === null ? {} : args, `${op}:`);
}

/** What is wrong with an op's result data, or '' (also when the op's data is not described). */
«export »function checkData(op«: string», data«: unknown»)«: string» {
  if (!hasOwn(TABLES.ops, op)) { return `unknown operation: ${op}`; }
  const node = TABLES.ops[op].data;
  if (!node) { return ''; }
  if (data === undefined || data === null) { return `${op} data is required`; }
  return checkNode(node, data, `${op} data`);
}

/** What is wrong with `value` as the type `type` (a $defs name: Msg, Item, ChatPage, ...), or ''. */
«export »function validate(type«: string», value«: unknown»)«: string» {
  if (!hasOwn(TABLES.defs, type)) { return `unknown type: ${type}`; }
  if (value === undefined || value === null) { return `${type} is required`; }
  return checkNode(TABLES.defs[type], value, type);
}
"#;

pub(crate) fn strip(template: &str, ts: bool) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(a) = rest.find('«') {
        out.push_str(&rest[..a]);
        let after = &rest[a + '«'.len_utf8()..];
        let b = after.find('»').expect("closing »");
        if ts {
            out.push_str(&after[..b]);
        }
        rest = &after[b + '»'.len_utf8()..];
    }
    out.push_str(rest);
    out
}

fn header(s: &Schema) -> String {
    format!(
        "// Generated by `cargo xtask schema` from schema/: do not edit.\n// The hub protocol {} (plan/12 §6): constants, the op table and the validators.\n",
        s.protocol
    )
}

/// v2's link/ops.js row shape, so the hub can use this table where it used ops.js.
fn v2_row(row: &Map<String, Value>, args: &Node) -> Value {
    let mut m = Map::new();
    for k in [
        "name",
        "tool",
        "grant",
        "agentGrant",
        "agentsIf",
        "readOnly",
        "destructive",
        "confirm",
        "routable",
        "since",
        "feature",
        "cli",
        "description",
    ] {
        if let Some(v) = row.get(k) {
            m.insert(k.into(), v.clone());
        }
    }
    if row.get("agents") == Some(&Value::Bool(false)) {
        m.insert("agents".into(), json!(false));
    }
    let mut a = Map::new();
    if let Node::Obj(o) = args {
        for p in &o.props {
            let mut s = Map::new();
            let (ty, min, max, max_len, max_items) = match &p.node {
                Node::Str { max, .. } => ("string", None, None, *max, None),
                Node::Int { min, max } => ("integer", *min, *max, None, None),
                Node::Num { min, max } => ("number", *min, *max, None, None),
                Node::Bool => ("boolean", None, None, None, None),
                Node::Arr { max_items, .. } => ("array", None, None, None, *max_items),
                Node::Obj(_) => ("object", None, None, None, None),
                _ => ("any", None, None, None, None),
            };
            s.insert("type".into(), json!(ty));
            if p.required {
                s.insert("required".into(), json!(true));
            }
            let n = |x: f64| {
                if x.fract() == 0.0 {
                    json!(x as i64)
                } else {
                    json!(x)
                }
            };
            if let Some(x) = min {
                s.insert("min".into(), n(x));
            }
            if let Some(x) = max {
                s.insert("max".into(), n(x));
            }
            if let Some(x) = max_len {
                s.insert("maxLength".into(), n(x));
            }
            if let Some(x) = max_items {
                s.insert("maxItems".into(), n(x));
            }
            if p.cli {
                s.insert("cli".into(), json!(true));
            }
            if !p.description.is_empty() {
                s.insert("description".into(), json!(p.description));
            }
            a.insert(p.name.clone(), Value::Object(s));
        }
    }
    m.insert("args".into(), Value::Object(a));
    Value::Object(m)
}

fn codes(s: &Schema) -> Value {
    let mut m = Map::new();
    for c in &s.codes {
        m.insert(c.code.clone(), json!({ "word": c.word, "exit": c.exit }));
    }
    Value::Object(m)
}

fn client_codes(s: &Schema) -> Value {
    let mut m = Map::new();
    for c in &s.client_codes {
        m.insert(c.word.clone(), json!({ "exit": c.exit }));
    }
    Value::Object(m)
}

fn bye_codes(s: &Schema) -> Value {
    json!(s.bye_codes.iter().map(|(c, _)| c).collect::<Vec<_>>())
}

fn wire(s: &Schema) -> Value {
    let mut m = Map::new();
    for (name, v) in &s.wire {
        let v = match v {
            WireValue::Int(n) => json!(n),
            WireValue::Bytes(b) => json!(String::from_utf8_lossy(b)),
        };
        m.insert(name.clone(), v);
    }
    Value::Object(m)
}

pub fn js(s: &Schema, hash: &str, tables: &Tables) -> String {
    let mut o = header(s);
    o.push_str("'use strict';\n\n");
    let _ = writeln!(
        o,
        "const PROTOCOL = {};\nconst MIN_PROTOCOL = {};\nconst ITEMS_UI = {};\n/** sha256 of schema/ops.json: welcome.schema. */\nconst SCHEMA_HASH = '{hash}';",
        s.protocol, s.min_protocol, s.items_ui
    );
    let _ = writeln!(
        o,
        "/** Each ErrorCode's CLI word and exit (plan/11 §4.4). */\nconst ERROR_CODES = {};",
        serde_json::to_string(&codes(s)).expect("codes")
    );
    let _ = writeln!(
        o,
        "/** Client-side states with a CLI word and exit but no hub error (x-clientCodes). */\nconst CLIENT_CODES = {};\n/** The codes a hub may close a connection with (x-byeCodes). */\nconst BYE_CODES = {};\n/** The wire format's constants (x-wire, plan/05-deep §3.1). */\nconst WIRE = {};",
        client_codes(s),
        bye_codes(s),
        wire(s)
    );
    let rows: Vec<Value> = s.ops.iter().map(|op| v2_row(&op.row, &op.args)).collect();
    let _ = writeln!(
        o,
        "/** The op table in v2's link/ops.js shape (string maxLength written out). */\nconst OPS = ["
    );
    for r in rows {
        let _ = writeln!(o, "  {},", serde_json::to_string(&r).expect("row"));
    }
    o.push_str("];\nconst byName = Object.fromEntries(OPS.map((op) => [op.name, op]));\n");
    let _ = writeln!(
        o,
        "/** The validator tables (xtask/src/vir.rs). */\nconst TABLES = {};",
        tables.json
    );
    o.push_str(&strip(CHECKER, false));
    o.push_str("\n/** v2's check(op, args) signature: `op` is a row of OPS. */\nfunction check(op, args) { return checkArgs(op.name, args); }\n\nmodule.exports = { PROTOCOL, MIN_PROTOCOL, ITEMS_UI, SCHEMA_HASH, ERROR_CODES, CLIENT_CODES, BYE_CODES, WIRE, OPS, byName, TABLES, check, checkArgs, checkData, validate };\n");
    o
}

fn ident(name: &str) -> String {
    let ok = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if ok {
        name.to_string()
    } else {
        format!("{name:?}")
    }
}

pub(crate) fn ts_ty(n: &Node, indent: &str) -> Result<String, String> {
    Ok(match n {
        Node::Any => "unknown".into(),
        Node::Bool => "boolean".into(),
        Node::Str {
            enumv: Some(e),
            open,
            ..
        } => {
            let mut known: Vec<String> = e.iter().map(|v| format!("{v:?}")).collect();
            if *open {
                // Keeps the known values in editors' hints while taking any string.
                known.push("(string & {})".into());
            }
            known.join(" | ")
        }
        Node::Str { .. } => "string".into(),
        Node::Int { .. } | Node::Num { .. } => "number".into(),
        Node::Arr { items: Some(i), .. } => {
            let inner = ts_ty(i, indent)?;
            if inner.contains(' ') && !inner.starts_with('{') {
                format!("({inner})[]")
            } else {
                format!("{inner}[]")
            }
        }
        Node::Arr { items: None, .. } => "unknown[]".into(),
        Node::Obj(o) if o.props.is_empty() => "Record<string, unknown>".into(),
        Node::Obj(o) => {
            let inner = format!("{indent}  ");
            let mut t = String::from("{\n");
            t.push_str(&ts_props(&o.props, &inner, None)?);
            if o.extra.is_some() {
                let _ = writeln!(t, "{inner}[key: string]: unknown;");
            }
            let _ = write!(t, "{indent}}}");
            t
        }
        Node::Ref(r) => r.clone(),
        Node::Tag(v) => format!("{v:?}"),
        Node::Union(_) => return Err("inline union".into()),
    })
}

pub(crate) fn ts_props(props: &[Prop], indent: &str, skip: Option<&str>) -> Result<String, String> {
    let mut t = String::new();
    for p in props {
        if Some(p.name.as_str()) == skip {
            continue;
        }
        if !p.description.is_empty() {
            let _ = writeln!(t, "{indent}/** {} */", p.description.replace("*/", "* /"));
        }
        let _ = writeln!(
            t,
            "{indent}{}{}: {};",
            ident(&p.name),
            if p.required { "" } else { "?" },
            ts_ty(&p.node, indent)?
        );
    }
    Ok(t)
}

pub fn ts(s: &Schema, hash: &str, tables: &Tables) -> Result<String, String> {
    let mut o = header(s);
    o.push_str("// Types for the phone (and the islands): unknown fields may come and are to be ignored.\n\n");
    let _ = writeln!(
        o,
        "export const PROTOCOL = {};\nexport const MIN_PROTOCOL = {};\nexport const ITEMS_UI = {};\nexport const SCHEMA_HASH = '{hash}';",
        s.protocol, s.min_protocol, s.items_ui
    );
    let _ = writeln!(
        o,
        "export const ERROR_CODES: Record<ErrorCode, {{ word: string; exit: number }}> = {};\n",
        serde_json::to_string(&codes(s)).expect("codes")
    );
    let _ = writeln!(
        o,
        "export const CLIENT_CODES: Record<string, {{ exit: number }}> = {};\nexport const BYE_CODES: readonly ErrorCode[] = {};\nexport const WIRE = {} as const;\n",
        client_codes(s),
        bye_codes(s),
        wire(s)
    );
    for d in &s.defs {
        if !d.description.is_empty() {
            let _ = writeln!(o, "/** {} */", d.description.replace("*/", "* /"));
        }
        match &d.node {
            Node::Obj(ob) => {
                let _ = writeln!(o, "export interface {} {{", d.name);
                o.push_str(&ts_props(&ob.props, "  ", None)?);
                if ob.extra.is_some() {
                    o.push_str("  [key: string]: unknown;\n");
                }
                o.push_str("}\n");
            }
            Node::Union(u) => {
                let variants: Vec<String> = u.variants.iter().map(|(_, v)| v.clone()).collect();
                if u.common.is_empty() {
                    let _ = writeln!(o, "export type {} = {};", d.name, variants.join(" | "));
                } else {
                    let _ = writeln!(o, "export interface {}Common {{", d.name);
                    o.push_str(&ts_props(&u.common, "  ", None)?);
                    o.push_str("}\n");
                    let _ = writeln!(
                        o,
                        "export type {} = {}Common & ({});",
                        d.name,
                        d.name,
                        variants.join(" | ")
                    );
                }
            }
            other => {
                let _ = writeln!(o, "export type {} = {};", d.name, ts_ty(other, "")?);
            }
        }
    }
    o.push('\n');
    let mut args_map = String::from("/** Each op's arguments. */\nexport interface OpArgs {\n");
    let mut data_map =
        String::from("/** Each described op's data. */\nexport interface OpData {\n");
    for op in &s.ops {
        let base = pascal(&op.name);
        let _ = writeln!(o, "export type {base}Args = {};", ts_ty(&op.args, "")?);
        let _ = writeln!(args_map, "  {:?}: {base}Args;", op.name);
        if let Some(d) = &op.data {
            let _ = writeln!(o, "export type {base}Data = {};", ts_ty(d, "")?);
            let _ = writeln!(data_map, "  {:?}: {base}Data;", op.name);
        }
    }
    o.push('\n');
    o.push_str(&args_map);
    o.push_str("}\n");
    o.push_str(&data_map);
    o.push_str("}\n\n");
    o.push_str("export type Prop = [string, Node, boolean];\nexport type Node =\n  | { t: 'any' }\n  | { t: 'bool' }\n  | { t: 'str'; max?: number; enum?: string[] }\n  | { t: 'int' | 'num'; min?: number; max?: number }\n  | { t: 'arr'; items?: Node; maxItems?: number; maxJson?: number }\n  | { t: 'obj'; props: Prop[]; deny?: boolean; maxJson?: number }\n  | { t: 'ref'; to: string }\n  | { t: 'tag'; v: string }\n  | { t: 'union'; tag: string; props: Prop[]; variants: Record<string, string> };\n");
    let _ = writeln!(
        o,
        "/** The validator tables (xtask/src/vir.rs). */\nexport const TABLES: {{ defs: Record<string, Node>; ops: Record<string, {{ args: Node; data?: Node }}> }} = {};",
        tables.json
    );
    o.push_str(&strip(CHECKER, true));
    Ok(o)
}
