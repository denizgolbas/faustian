//! The review ledger's own tables, from `schema/review-ledger.json` (plan/04-deep §4).
//!
//! The record types themselves are ordinary `$defs`: `ir.rs` reads them with the rest, so their
//! Rust types, validators and docs come out of the other generators. What those cannot carry is
//! here: the constants of the format (`x-ledger`), the string shapes (`x-formats`, and which field
//! has which: `x-format`), the values a writer may write into the open enums (`x-open-enum`), and
//! each record type's fields in schema order (the order the writer writes them in).
//!
//! Writes `schema/gen/review-ledger.js` (the hub's writer, `hub/review-ledger`) and
//! `crates/faustian-review-ledger/src/generated.rs` (the Rust reader).

use serde_json::{Map, Value};
use std::fmt::Write as _;
use std::path::Path;

const FILE: &str = "review-ledger.json";
/// The union every record is a variant of, and the defs of the two small files beside the segments.
const RECORD: &str = "LedgerRecord";
const FILES: &[&str] = &["LedgerFormat", "LedgerProject"];

struct Ledger {
    format: String,
    v: u64,
    segment_bytes: u64,
    segment_digits: u64,
    lock_file: String,
    /// (name, pattern, description), in schema order.
    formats: Vec<(String, String, String)>,
    /// (record type, def name, fields in schema order without the tag), in schema order.
    types: Vec<(String, String, Vec<String>)>,
    /// The fields on every record, in schema order.
    common: Vec<String>,
    /// (def name, steps to the string, format), for every record def and file def.
    shapes: Vec<(String, Vec<String>, String)>,
    /// (def name, steps to the string, the values known today) for every `x-open-enum` field.
    open: Vec<(String, Vec<String>, Vec<String>)>,
}

fn load(root: &Path) -> Result<Ledger, String> {
    let at = format!("schema/{FILE}");
    let text = std::fs::read_to_string(root.join("schema").join(FILE))
        .map_err(|e| format!("{at}: {e}"))?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("{at}: {e}"))?;
    let x = doc
        .get("x-ledger")
        .and_then(Value::as_object)
        .ok_or(format!("{at}: no x-ledger"))?;
    let s = |k: &str| {
        x.get(k)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or(format!("{at}: x-ledger.{k} must be a string"))
    };
    let n = |k: &str| {
        x.get(k)
            .and_then(Value::as_u64)
            .ok_or(format!("{at}: x-ledger.{k} must be a whole number"))
    };
    let defs = doc
        .get("$defs")
        .and_then(Value::as_object)
        .ok_or(format!("{at}: no $defs"))?;

    let mut formats = Vec::new();
    for (name, f) in doc
        .get("x-formats")
        .and_then(Value::as_object)
        .ok_or(format!("{at}: no x-formats"))?
    {
        let pattern = f
            .get("pattern")
            .and_then(Value::as_str)
            .ok_or(format!("{at}: x-formats.{name} has no pattern"))?;
        if !pattern.starts_with('^') || !pattern.ends_with('$') {
            return Err(format!(
                "{at}: x-formats.{name}: a pattern must cover the whole string (^...$)"
            ));
        }
        let description = f.get("description").and_then(Value::as_str).unwrap_or("");
        formats.push((name.clone(), pattern.to_string(), description.to_string()));
    }

    let record = defs
        .get(RECORD)
        .and_then(Value::as_object)
        .ok_or(format!("{at}: no {RECORD}"))?;
    let tag = record
        .get("x-tag")
        .and_then(Value::as_str)
        .ok_or(format!("{at}: {RECORD} has no x-tag"))?;
    let common: Vec<String> = props(record).map(|(k, _)| k.clone()).collect();
    let mut types = Vec::new();
    let mut roots = Vec::new();
    for variant in record
        .get("oneOf")
        .and_then(Value::as_array)
        .ok_or(format!("{at}: {RECORD} has no oneOf"))?
    {
        let name = ref_name(variant).ok_or(format!("{at}: {RECORD} oneOf must be $refs"))?;
        let def = defs
            .get(name)
            .and_then(Value::as_object)
            .ok_or(format!("{at}: no {name}"))?;
        let value = def
            .get("properties")
            .and_then(|p| p.get(tag))
            .and_then(|t| t.get("const"))
            .and_then(Value::as_str)
            .ok_or(format!("{at}: {name} has no {tag} const"))?;
        let fields: Vec<String> = props(def)
            .map(|(k, _)| k.clone())
            .filter(|k| k != tag)
            .collect();
        for f in &fields {
            if common.contains(f) {
                return Err(format!("{at}: {name}.{f} is also a field of every record"));
            }
        }
        types.push((value.to_string(), name.to_string(), fields));
        roots.push(name.to_string());
    }
    roots.extend(FILES.iter().map(|f| f.to_string()));

    let mut shapes = Vec::new();
    let mut open = Vec::new();
    for name in &roots {
        let def = defs.get(name).ok_or(format!("{at}: no {name}"))?;
        let mut found = Vec::new();
        let mut enums = Vec::new();
        walk(def, defs, &mut Vec::new(), &mut found, &mut enums, 0)
            .map_err(|e| format!("{at}: {name}: {e}"))?;
        for (steps, values) in enums {
            open.push((name.clone(), steps, values));
        }
        for (steps, format) in found {
            if !formats.iter().any(|(f, _, _)| *f == format) {
                return Err(format!(
                    "{at}: {name}.{}: x-format {format} is not in x-formats",
                    steps.join(".")
                ));
            }
            shapes.push((name.clone(), steps, format));
        }
    }
    for (f, _, _) in &formats {
        if !shapes.iter().any(|(_, _, used)| used == f) {
            return Err(format!("{at}: x-formats.{f} is used by no field"));
        }
    }
    Ok(Ledger {
        format: s("format")?,
        v: n("v")?,
        segment_bytes: n("segmentBytes")?,
        segment_digits: n("segmentDigits")?,
        lock_file: s("lockFile")?,
        formats,
        types,
        common,
        shapes,
        open,
    })
}

fn props(def: &Map<String, Value>) -> impl Iterator<Item = (&String, &Value)> {
    def.get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}

fn ref_name(v: &Value) -> Option<&str> {
    v.get("$ref")
        .and_then(Value::as_str)
        .and_then(|r| r.strip_prefix("#/$defs/"))
}

/// Every string with an `x-format` under `node`, with the steps to it: a field name, or `[]` for
/// each entry of a list.
fn walk(
    node: &Value,
    defs: &Map<String, Value>,
    steps: &mut Vec<String>,
    found: &mut Vec<(Vec<String>, String)>,
    enums: &mut Vec<(Vec<String>, Vec<String>)>,
    depth: usize,
) -> Result<(), String> {
    if depth > 16 {
        return Err("defs refer to each other without end".into());
    }
    if let Some(name) = ref_name(node) {
        let def = defs.get(name).ok_or(format!("no {name}"))?;
        return walk(def, defs, steps, found, enums, depth + 1);
    }
    let Some(o) = node.as_object() else {
        return Ok(());
    };
    if let Some(format) = o.get("x-format") {
        let format = format.as_str().ok_or("x-format must be a string")?;
        if o.get("type").and_then(Value::as_str) != Some("string") {
            return Err(format!("{}: x-format on a non-string", steps.join(".")));
        }
        found.push((steps.clone(), format.to_string()));
    }
    if o.get("x-open-enum") == Some(&Value::Bool(true)) {
        let values = o
            .get("enum")
            .and_then(Value::as_array)
            .ok_or(format!("{}: x-open-enum without an enum", steps.join(".")))?
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        enums.push((steps.clone(), values));
    }
    if let Some(items) = o.get("items") {
        steps.push("[]".into());
        walk(items, defs, steps, found, enums, depth + 1)?;
        steps.pop();
    }
    for (name, p) in props(o) {
        steps.push(name.clone());
        walk(p, defs, steps, found, enums, depth + 1)?;
        steps.pop();
    }
    Ok(())
}

/// A JavaScript regular expression literal for a pattern.
fn regex_literal(pattern: &str) -> String {
    format!("/{}/", pattern.replace('/', "\\/"))
}

fn js(l: &Ledger) -> String {
    let q = |s: &str| serde_json::to_string(s).expect("a string");
    let list = |v: &[String]| v.iter().map(|s| q(s)).collect::<Vec<_>>().join(", ");
    let mut o = String::from(
        "// Generated by `cargo xtask schema` from schema/review-ledger.json: do not edit.\n// The review ledger's constants, string shapes and field order (plan/04-deep §4). The record\n// types and their validator are in proto.js (validate('LedgerRecord', record)).\n'use strict';\n\n",
    );
    let _ = writeln!(
        o,
        "/** format.json's `format`. */\nconst FORMAT = {};",
        q(&l.format)
    );
    let _ = writeln!(
        o,
        "/** The ledger's major version: the only one this writer writes. */\nconst VERSION = {};",
        l.v
    );
    let _ = writeln!(
        o,
        "/** A segment is closed when the next batch would take it past this many bytes. */\nconst SEGMENT_BYTES = {};",
        l.segment_bytes
    );
    let _ = writeln!(
        o,
        "/** Digits in a segment's name: 000001.jsonl. */\nconst SEGMENT_DIGITS = {};",
        l.segment_digits
    );
    let _ = writeln!(
        o,
        "/** The single writer's lock, in the ledger folder. */\nconst LOCK_FILE = {};",
        q(&l.lock_file)
    );
    o.push_str("\n/** The string shapes (schema x-formats). */\nconst FORMATS = {\n");
    for (name, pattern, description) in &l.formats {
        let _ = writeln!(
            o,
            "  // {description}\n  {}: {},",
            q(name),
            regex_literal(pattern)
        );
    }
    o.push_str("};\n\n/** The fields on every record, in the order they are written. */\n");
    let _ = writeln!(o, "const COMMON = [{}];", list(&l.common));
    o.push_str("\n/** Each record type: its def and its own fields, in the order they are written. */\nconst TYPES = {\n");
    for (value, def, fields) in &l.types {
        let _ = writeln!(
            o,
            "  {}: {{ def: {}, fields: [{}] }},",
            q(value),
            q(def),
            list(fields)
        );
    }
    o.push_str("};\n\n/** def → [steps to a string ('[]' = each entry of a list), its format]. */\nconst SHAPES = {\n");
    let mut names: Vec<&String> = Vec::new();
    for (def, _, _) in &l.shapes {
        if !names.contains(&def) {
            names.push(def);
        }
    }
    for def in names {
        let rows: Vec<String> = l
            .shapes
            .iter()
            .filter(|(d, _, _)| d == def)
            .map(|(_, steps, format)| format!("[[{}], {}]", list(steps), q(format)))
            .collect();
        let _ = writeln!(o, "  {def}: [{}],", rows.join(", "));
    }
    o.push_str("};\n\n/**\n * def → [steps to a string, the values a writer may write]. These enums are open: a reader\n * takes any other string as \"other\"; a writer writes only these.\n */\nconst OPEN_ENUMS = {\n");
    let mut names: Vec<&String> = Vec::new();
    for (def, _, _) in &l.open {
        if !names.contains(&def) {
            names.push(def);
        }
    }
    for def in names {
        let rows: Vec<String> = l
            .open
            .iter()
            .filter(|(d, _, _)| d == def)
            .map(|(_, steps, values)| format!("[[{}], [{}]]", list(steps), list(values)))
            .collect();
        let _ = writeln!(o, "  {def}: [{}],", rows.join(", "));
    }
    o.push_str("};\n\nmodule.exports = { FORMAT, VERSION, SEGMENT_BYTES, SEGMENT_DIGITS, LOCK_FILE, FORMATS, COMMON, TYPES, SHAPES, OPEN_ENUMS };\n");
    o
}

fn rust(l: &Ledger) -> String {
    let list = |v: &[String]| {
        v.iter()
            .map(|s| format!("{s:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut o = String::from(
        "// Generated by `cargo xtask schema` from schema/review-ledger.json: do not edit.\n//! The review ledger's constants and string shapes (plan/04-deep §4). The record types are\n//! `faustian_proto::LedgerRecord` and its variants.\n\n",
    );
    let _ = writeln!(
        o,
        "/// format.json's `format`.\npub const FORMAT: &str = {:?};",
        l.format
    );
    let _ = writeln!(
        o,
        "/// The ledger's major version this reader understands.\npub const VERSION: u64 = {};",
        l.v
    );
    let _ = writeln!(
        o,
        "/// A segment is closed when the next batch would take it past this many bytes.\npub const SEGMENT_BYTES: u64 = {};",
        l.segment_bytes
    );
    let _ = writeln!(
        o,
        "/// Digits in a segment's name: 000001.jsonl.\npub const SEGMENT_DIGITS: usize = {};",
        l.segment_digits
    );
    let _ = writeln!(
        o,
        "/// The single writer's lock, in the ledger folder.\npub const LOCK_FILE: &str = {:?};",
        l.lock_file
    );
    o.push_str("\n/// The string shapes (schema x-formats): (name, the pattern the JavaScript side checks with).\n/// `crate::format::fits` checks the same by hand; the golden cases hold the two together.\npub const FORMATS: &[(&str, &str)] = &[\n");
    for (name, pattern, _) in &l.formats {
        let _ = writeln!(o, "    ({name:?}, {pattern:?}),");
    }
    o.push_str("];\n\n/// The fields on every record.\n");
    let _ = writeln!(o, "pub const COMMON: &[&str] = &[{}];", list(&l.common));
    o.push_str("\n/// (record type, def, its own fields in schema order).\npub const TYPES: &[(&str, &str, &[&str])] = &[\n");
    for (value, def, fields) in &l.types {
        let _ = writeln!(o, "    ({value:?}, {def:?}, &[{}]),", list(fields));
    }
    o.push_str("];\n\n/// (def, steps to a string: a field, or \"[]\" for each entry of a list; its format).\npub const SHAPES: &[(&str, &[&str], &str)] = &[\n");
    for (def, steps, format) in &l.shapes {
        let _ = writeln!(o, "    ({def:?}, &[{}], {format:?}),", list(steps));
    }
    o.push_str("];\n\n/// (def, steps to a string, the values known today) for the open enums: any other string is\n/// read as \"other\" (the generated types' `Unknown`), never as damage.\npub const OPEN_ENUMS: &[(&str, &[&str], &[&str])] = &[\n");
    for (def, steps, values) in &l.open {
        let _ = writeln!(o, "    ({def:?}, &[{}], &[{}]),", list(steps), list(values));
    }
    o.push_str("];\n");
    o
}

/// The generated files, as (path from the repository root, contents).
pub fn files(root: &Path) -> Result<Vec<(String, String)>, String> {
    let l = load(root)?;
    Ok(vec![
        ("schema/gen/review-ledger.js".to_string(), js(&l)),
        (
            "crates/faustian-review-ledger/src/generated.rs".to_string(),
            rust(&l),
        ),
    ])
}
