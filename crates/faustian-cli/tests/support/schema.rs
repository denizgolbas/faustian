//! A JSON Schema 2020-12 validator for exactly the keywords schemars writes into
//! `schema/cli-output.v1.json`, and the `schema-compat` rule (plan/11 §4.2). Any other keyword is
//! an error, so nothing is skipped without a word (as xtask/src/ir.rs does for the hub's
//! schema). No outside crate: jsonschema and boon both bring an MIT-0 dependency.

#![allow(dead_code)]

use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// Words that only describe.
const ANNOTATIONS: &[&str] = &[
    "description",
    "title",
    "$schema",
    "$id",
    "$comment",
    "$defs",
    "x-open-enum",
    "default",
    "examples",
];

/// The keywords this validator checks.
pub const KEYWORDS: &[&str] = &[
    "type",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "$ref",
    "allOf",
    "oneOf",
    "anyOf",
    "const",
    "enum",
    "minimum",
    "maximum",
    "minLength",
    "maxLength",
    "format",
];

pub struct Validator<'a> {
    root: &'a Value,
}

impl<'a> Validator<'a> {
    pub fn new(root: &'a Value) -> Self {
        Validator { root }
    }

    /// The errors of `v` against the root schema; none when it is valid.
    pub fn errors(&self, v: &Value) -> Vec<String> {
        let mut out = Vec::new();
        self.check(self.root, v, "$", &mut out);
        out
    }

    fn def(&self, r: &str) -> Result<&'a Value, String> {
        let name = r
            .strip_prefix("#/$defs/")
            .ok_or_else(|| format!("$ref {r:?}: only #/$defs/… is read"))?;
        self.root["$defs"]
            .get(name)
            .ok_or_else(|| format!("$ref {r:?}: no such def"))
    }

    fn check(&self, s: &Value, v: &Value, at: &str, out: &mut Vec<String>) {
        let s = match s {
            Value::Bool(true) => return,
            Value::Bool(false) => {
                out.push(format!("{at}: nothing is allowed here"));
                return;
            }
            Value::Object(o) => o,
            _ => {
                out.push(format!("{at}: the schema is not an object"));
                return;
            }
        };
        for k in s.keys() {
            if !ANNOTATIONS.contains(&k.as_str()) && !KEYWORDS.contains(&k.as_str()) {
                out.push(format!("{at}: schema keyword {k:?} is not understood"));
            }
        }
        if let Some(t) = s.get("type") {
            let types: Vec<&str> = match t {
                Value::String(t) => vec![t.as_str()],
                Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
                _ => vec![],
            };
            if !types.iter().any(|t| is_type(v, t)) {
                out.push(format!("{at}: {} is not {}", kind(v), types.join("|")));
                return;
            }
        }
        if let Some(c) = s.get("const")
            && v != c
        {
            out.push(format!("{at}: {v} is not {c}"));
        }
        if let Some(Value::Array(e)) = s.get("enum")
            && !e.contains(v)
        {
            out.push(format!(
                "{at}: {v} is not one of {}",
                Value::Array(e.clone())
            ));
        }
        if let Some(n) = v.as_f64() {
            if let Some(m) = s.get("minimum").and_then(Value::as_f64)
                && n < m
            {
                out.push(format!("{at}: {n} < {m}"));
            }
            if let Some(m) = s.get("maximum").and_then(Value::as_f64)
                && n > m
            {
                out.push(format!("{at}: {n} > {m}"));
            }
        }
        if let Some(f) = s.get("format").and_then(Value::as_str) {
            format(f, v, at, out);
        }
        if let Some(t) = v.as_str() {
            let len = t.chars().count() as u64;
            if s.get("minLength")
                .and_then(Value::as_u64)
                .is_some_and(|m| len < m)
            {
                out.push(format!("{at}: shorter than minLength"));
            }
            if s.get("maxLength")
                .and_then(Value::as_u64)
                .is_some_and(|m| len > m)
            {
                out.push(format!("{at}: longer than maxLength"));
            }
        }
        if let Some(o) = v.as_object() {
            self.object(s, o, at, out);
        }
        if let (Some(items), Some(a)) = (s.get("items"), v.as_array()) {
            for (i, x) in a.iter().enumerate() {
                self.check(items, x, &format!("{at}[{i}]"), out);
            }
        }
        if let Some(r) = s.get("$ref").and_then(Value::as_str) {
            match self.def(r) {
                Ok(d) => self.check(d, v, at, out),
                Err(e) => out.push(format!("{at}: {e}")),
            }
        }
        if let Some(Value::Array(all)) = s.get("allOf") {
            for x in all {
                self.check(x, v, at, out);
            }
        }
        for (word, want_one) in [("oneOf", true), ("anyOf", false)] {
            if let Some(Value::Array(any)) = s.get(word) {
                let each: Vec<Vec<String>> = any
                    .iter()
                    .map(|x| {
                        let mut e = Vec::new();
                        self.check(x, v, at, &mut e);
                        e
                    })
                    .collect();
                let fits = each.iter().filter(|e| e.is_empty()).count();
                if fits == 0 || (want_one && fits > 1) {
                    out.push(format!("{at}: {word}: {fits} of {} fit", any.len()));
                    // The branch that came closest says why.
                    // (A branch of another document `type` is not the one meant.)
                    let other_type =
                        |e: &Vec<String>| e.iter().any(|m| m.starts_with(&format!("{at}.type: ")));
                    if let Some(near) = each
                        .iter()
                        .filter(|e| !e.is_empty())
                        .min_by_key(|e| (other_type(e), e.len()))
                    {
                        out.extend(near.iter().map(|e| format!("  (closest) {e}")));
                    }
                }
            }
        }
    }

    fn object(
        &self,
        s: &Map<String, Value>,
        o: &Map<String, Value>,
        at: &str,
        out: &mut Vec<String>,
    ) {
        if let Some(Value::Array(req)) = s.get("required") {
            for r in req.iter().filter_map(Value::as_str) {
                if !o.contains_key(r) {
                    out.push(format!("{at}: {r:?} is missing"));
                }
            }
        }
        let props = s.get("properties").and_then(Value::as_object);
        for (k, x) in o {
            let at = format!("{at}.{k}");
            match props.and_then(|p| p.get(k)) {
                Some(ps) => self.check(ps, x, &at, out),
                None => {
                    if let Some(extra) = s.get("additionalProperties") {
                        self.check(extra, x, &at, out);
                    }
                }
            }
        }
    }
}

fn is_type(v: &Value, t: &str) -> bool {
    match t {
        "null" => v.is_null(),
        "boolean" => v.is_boolean(),
        "string" => v.is_string(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        "number" => v.is_number(),
        "integer" => v.is_i64() || v.is_u64() || v.as_f64().is_some_and(|f| f.fract() == 0.0),
        _ => false,
    }
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn format(f: &str, v: &Value, at: &str, out: &mut Vec<String>) {
    let range = match f {
        "uint8" => Some((0.0, u8::MAX as f64)),
        "uint16" => Some((0.0, u16::MAX as f64)),
        "uint32" => Some((0.0, u32::MAX as f64)),
        "uint64" | "uint" => Some((0.0, u64::MAX as f64)),
        "int8" => Some((i8::MIN as f64, i8::MAX as f64)),
        "int16" => Some((i16::MIN as f64, i16::MAX as f64)),
        "int32" => Some((i32::MIN as f64, i32::MAX as f64)),
        "int64" | "int" => Some((i64::MIN as f64, i64::MAX as f64)),
        "double" | "float" => None,
        other => {
            out.push(format!("{at}: format {other:?} is not understood"));
            return;
        }
    };
    if let (Some((lo, hi)), Some(n)) = (range, v.as_f64())
        && (n < lo || n > hi)
    {
        out.push(format!("{at}: {n} is out of {f}"));
    }
}

/// `schema-compat` (plan/11 §4.2): what `new` breaks of `old` while `v` is the same. A document
/// type, a field or a required field may not go; a type may not widen or change; a `const`
/// may not change; a closed enum may not take new values. Adding types, fields and open-enum
/// values is fine. With another `v` (a major bump) nothing is compared.
pub fn compat(old: &Value, new: &Value) -> Vec<String> {
    let v = |s: &Value| s["$defs"]["envelope"]["properties"]["v"]["const"].clone();
    if v(old) != v(new) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let (Some(od), Some(nd)) = (old["$defs"].as_object(), new["$defs"].as_object()) else {
        return vec!["no $defs".into()];
    };
    for (name, o) in od {
        match nd.get(name) {
            None => out.push(format!("$defs/{name}: removed")),
            Some(n) => same(
                old,
                new,
                o,
                n,
                &format!("$defs/{name}"),
                &mut seen,
                &mut out,
            ),
        }
    }
    out
}

fn types(s: &Value) -> Option<BTreeSet<String>> {
    match s.get("type")? {
        Value::String(t) => Some([t.clone()].into()),
        Value::Array(a) => Some(
            a.iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect(),
        ),
        _ => None,
    }
}

fn same(
    old_root: &Value,
    new_root: &Value,
    o: &Value,
    n: &Value,
    at: &str,
    seen: &mut BTreeSet<(String, String)>,
    out: &mut Vec<String>,
) {
    if !seen.insert((at.to_string(), o.to_string())) {
        return;
    }
    if o == &Value::Bool(true) || o == n {
        return;
    }
    let (Some(oo), Some(no)) = (o.as_object(), n.as_object()) else {
        if n != &Value::Bool(true) {
            out.push(format!("{at}: changed"));
        }
        return;
    };
    match (types(o), types(n)) {
        (Some(ot), Some(nt)) if !nt.is_subset(&ot) => {
            out.push(format!("{at}: type {ot:?} became {nt:?}"));
        }
        (Some(_), None) if !no.contains_key("$ref") && !no.contains_key("allOf") => {
            out.push(format!("{at}: type is no longer said"));
        }
        _ => {}
    }
    if let Some(c) = oo.get("const")
        && no.get("const") != Some(c)
    {
        out.push(format!("{at}: const {c} changed"));
    }
    if let (Some(Value::Array(oe)), Some(Value::Array(ne))) = (oo.get("enum"), no.get("enum"))
        && no.get("x-open-enum") != Some(&Value::Bool(true))
    {
        for x in ne.iter().filter(|x| !oe.contains(x)) {
            out.push(format!("{at}: closed enum took {x}"));
        }
    }
    let req = |m: &Map<String, Value>| -> BTreeSet<String> {
        m.get("required")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    for r in req(oo).difference(&req(no)) {
        out.push(format!("{at}: {r:?} is no longer required"));
    }
    if let Some(op) = oo.get("properties").and_then(Value::as_object) {
        let np = no.get("properties").and_then(Value::as_object);
        for (k, os) in op {
            match np.and_then(|p| p.get(k)) {
                None => out.push(format!("{at}.{k}: removed")),
                Some(ns) => same(old_root, new_root, os, ns, &format!("{at}.{k}"), seen, out),
            }
        }
    }
    if let Some(oi) = oo.get("items") {
        match no.get("items") {
            None => out.push(format!("{at}[]: items removed")),
            Some(ni) => same(old_root, new_root, oi, ni, &format!("{at}[]"), seen, out),
        }
    }
    if let Some(or) = oo.get("$ref").and_then(Value::as_str) {
        match no.get("$ref").and_then(Value::as_str) {
            Some(nr) => {
                let od = lookup(old_root, or);
                let nd = lookup(new_root, nr);
                match (od, nd) {
                    (Some(od), Some(nd)) => {
                        same(old_root, new_root, od, nd, &format!("{at}→{nr}"), seen, out)
                    }
                    _ => out.push(format!("{at}: $ref {or} → {nr} does not resolve")),
                }
            }
            None => out.push(format!("{at}: $ref {or} removed")),
        }
    }
    for word in ["allOf", "oneOf", "anyOf"] {
        if let Some(Value::Array(oa)) = oo.get(word) {
            match no.get(word) {
                Some(Value::Array(na))
                    if na.len() >= oa.len() || word == "allOf" && na.len() == oa.len() =>
                {
                    for (i, (x, y)) in oa.iter().zip(na).enumerate() {
                        same(
                            old_root,
                            new_root,
                            x,
                            y,
                            &format!("{at}/{word}[{i}]"),
                            seen,
                            out,
                        );
                    }
                }
                _ => out.push(format!("{at}: {word} changed")),
            }
        }
    }
}

fn lookup<'a>(root: &'a Value, r: &str) -> Option<&'a Value> {
    root["$defs"].get(r.strip_prefix("#/$defs/")?)
}
