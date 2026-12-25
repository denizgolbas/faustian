//! The checker for the generated tables (`generated/tables.rs`; the node forms are described in
//! `xtask/src/vir.rs`). It must say exactly what the JavaScript and TypeScript checkers in
//! `schema/gen/` say, so it counts and compares as JavaScript does:
//!
//! - a string's length is in UTF-16 units (`"😀".length == 2`);
//! - every number is an f64 (`Number.isInteger(1.0)`; a u64 above 2^53 is rounded first);
//! - `x-maxJson` is the length of `JSON.stringify(value)`, numbers printed as JavaScript prints them;
//! - unknown keys are reported in `Object.keys` order (array-index keys first, ascending).
//!
//! The golden cases in `schema/tests/golden.json` hold all three to the same answers.

use crate::generated::tables::TABLES;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug)]
enum Node {
    Any,
    Bool,
    Str {
        max: Option<f64>,
        enumv: Option<Vec<String>>,
    },
    Int {
        min: Option<f64>,
        max: Option<f64>,
    },
    Num {
        min: Option<f64>,
        max: Option<f64>,
    },
    Arr {
        items: Option<Box<Node>>,
        max_items: Option<f64>,
        max_json: Option<f64>,
    },
    Obj {
        props: Vec<(String, Node, bool)>,
        deny: bool,
        max_json: Option<f64>,
    },
    Ref(String),
    Tag(String),
    Union {
        tag: String,
        props: Vec<(String, Node, bool)>,
        variants: HashMap<String, String>,
    },
}

struct Tables {
    defs: HashMap<String, Node>,
    ops: HashMap<String, (Node, Option<Node>)>,
}

fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn props(v: &Value) -> Vec<(String, Node, bool)> {
    v.get("props")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|p| {
                    (
                        p[0].as_str().unwrap_or_default().to_string(),
                        node(&p[1]),
                        p[2].as_bool().unwrap_or(false),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn node(v: &Value) -> Node {
    match v.get("t").and_then(Value::as_str).unwrap_or("any") {
        "bool" => Node::Bool,
        "str" => Node::Str {
            max: f(v, "max"),
            enumv: v.get("enum").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            }),
        },
        "int" => Node::Int {
            min: f(v, "min"),
            max: f(v, "max"),
        },
        "num" => Node::Num {
            min: f(v, "min"),
            max: f(v, "max"),
        },
        "arr" => Node::Arr {
            items: v.get("items").map(|i| Box::new(node(i))),
            max_items: f(v, "maxItems"),
            max_json: f(v, "maxJson"),
        },
        "obj" => Node::Obj {
            props: props(v),
            deny: v.get("deny") == Some(&Value::Bool(true)),
            max_json: f(v, "maxJson"),
        },
        "ref" => Node::Ref(v["to"].as_str().unwrap_or_default().to_string()),
        "tag" => Node::Tag(v["v"].as_str().unwrap_or_default().to_string()),
        "union" => Node::Union {
            tag: v["tag"].as_str().unwrap_or_default().to_string(),
            props: props(v),
            variants: v
                .get("variants")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .map(|(k, x)| (k.clone(), x.as_str().unwrap_or_default().to_string()))
                        .collect()
                })
                .unwrap_or_default(),
        },
        _ => Node::Any,
    }
}

fn parse(v: &Value) -> Result<Tables, String> {
    let defs = v["defs"]
        .as_object()
        .ok_or("tables: no defs")?
        .iter()
        .map(|(k, n)| (k.clone(), node(n)))
        .collect();
    let ops = match v.get("ops") {
        None => HashMap::new(),
        Some(o) => o
            .as_object()
            .ok_or("tables: ops is not an object")?
            .iter()
            .map(|(k, e)| (k.clone(), (node(&e["args"]), e.get("data").map(node))))
            .collect(),
    };
    Ok(Tables { defs, ops })
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let v: Value = serde_json::from_str(TABLES).expect("generated tables are JSON");
        parse(&v).expect("generated tables have defs and ops")
    })
}

/// Validator tables of another schema in the same form (`xtask/src/vir.rs`), checked by the
/// same code as the hub's: the island bridge's (`fa-island-proto`, `cargo xtask bridge`).
pub struct Checker(Tables);

impl Checker {
    /// `json` is `{"defs": {name: node}}` (an `ops` map is allowed and unused here).
    pub fn new(json: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(json).map_err(|e| format!("tables: {e}"))?;
        parse(&v).map(Self)
    }

    /// What is wrong with `value` as the def `ty`, or "": the text [`validate`] gives.
    pub fn validate(&self, ty: &str, value: Option<&Value>) -> String {
        let t = &self.0;
        let Some(node) = t.defs.get(ty) else {
            return format!("unknown type: {ty}");
        };
        match value {
            None | Some(Value::Null) => format!("{ty} is required"),
            Some(v) => check_node(t, node, v, ty),
        }
    }

    pub fn has(&self, ty: &str) -> bool {
        self.0.defs.contains_key(ty)
    }
}

/// A number as JavaScript prints it (`String(x)`).
pub fn js_num(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    let sign = if x < 0.0 { "-" } else { "" };
    // `{:e}` is the shortest form that reads back the same: the digits JavaScript prints.
    let e = format!("{:e}", x.abs());
    let (mant, exp) = e.split_once('e').expect("exponent form");
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i64;
    let n = exp.parse::<i64>().expect("exponent") + 1;
    let mut out = String::from(sign);
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.push_str(&"0".repeat((n - k) as usize));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.push_str(&"0".repeat((-n) as usize));
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if n > 0 { '+' } else { '-' });
        out.push_str(&(n - 1).abs().to_string());
    }
    out
}

fn num_of(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `JSON.stringify(s).length` for a string.
fn js_string_json_len(s: &str) -> usize {
    let mut n = 2;
    for c in s.chars() {
        n += match c {
            '"' | '\\' | '\u{8}' | '\u{c}' | '\n' | '\r' | '\t' => 2,
            c if (c as u32) < 0x20 => 6,
            c => c.len_utf16(),
        };
    }
    n
}

/// `JSON.stringify(v).length`.
pub fn js_json_len(v: &Value) -> usize {
    match v {
        Value::Null => 4,
        Value::Bool(b) => {
            if *b {
                4
            } else {
                5
            }
        }
        Value::Number(n) => js_num(n.as_f64().unwrap_or(f64::NAN)).len(),
        Value::String(s) => js_string_json_len(s),
        Value::Array(a) => 2 + a.iter().map(js_json_len).sum::<usize>() + a.len().saturating_sub(1),
        Value::Object(o) => {
            2 + o
                .iter()
                .map(|(k, x)| js_string_json_len(k) + 1 + js_json_len(x))
                .sum::<usize>()
                + o.len().saturating_sub(1)
        }
    }
}

/// An array index key as JavaScript orders object keys: "0" … "4294967294".
fn index_key(k: &str) -> Option<u32> {
    if k.is_empty() || (k.len() > 1 && k.starts_with('0')) || !k.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    k.parse::<u64>()
        .ok()
        .filter(|n| *n < 4_294_967_295)
        .map(|n| n as u32)
}

/// The keys of `o` in `Object.keys` order.
fn js_keys(o: &Map<String, Value>) -> Vec<&String> {
    let mut idx: Vec<(u32, &String)> = o
        .keys()
        .filter_map(|k| index_key(k).map(|n| (n, k)))
        .collect();
    idx.sort_by_key(|(n, _)| *n);
    let mut out: Vec<&String> = idx.into_iter().map(|(_, k)| k).collect();
    out.extend(o.keys().filter(|k| index_key(k).is_none()));
    out
}

fn join(path: &str, name: &str) -> String {
    if path.ends_with(':') {
        format!("{path} {name}")
    } else {
        format!("{path}.{name}")
    }
}

fn check_props(
    t: &Tables,
    props: &[(String, Node, bool)],
    v: &Map<String, Value>,
    path: &str,
) -> String {
    for (name, node, required) in props {
        match v.get(name) {
            None | Some(Value::Null) => {
                if *required {
                    return format!("{} is required", join(path, name));
                }
            }
            Some(x) => {
                let e = check_node(t, node, x, &join(path, name));
                if !e.is_empty() {
                    return e;
                }
            }
        }
    }
    String::new()
}

fn check_node(t: &Tables, node: &Node, v: &Value, path: &str) -> String {
    match node {
        Node::Any => String::new(),
        Node::Ref(r) => match t.defs.get(r) {
            Some(n) => check_node(t, n, v, path),
            None => format!("{path}: unknown schema node"),
        },
        Node::Tag(want) => {
            if v.as_str() == Some(want.as_str()) {
                String::new()
            } else {
                format!(
                    "{path} must be {}",
                    serde_json::to_string(want).unwrap_or_default()
                )
            }
        }
        Node::Bool => {
            if v.is_boolean() {
                String::new()
            } else {
                format!("{path} must be a boolean")
            }
        }
        Node::Str { max, enumv } => {
            let Some(s) = v.as_str() else {
                return format!("{path} must be a string");
            };
            if max.is_some_and(|m| utf16_len(s) as f64 > m) {
                return format!("{path} is too long");
            }
            if let Some(e) = enumv
                && !e.iter().any(|x| x == s)
            {
                return format!("{path} must be one of: {}", e.join(", "));
            }
            String::new()
        }
        Node::Int { min, max } | Node::Num { min, max } => {
            let int = matches!(node, Node::Int { .. });
            let x = num_of(v);
            let ok = match x {
                Some(x) => !int || (x.is_finite() && x.trunc() == x),
                None => false,
            };
            if !ok {
                return format!(
                    "{path} must be {}",
                    if int { "a whole number" } else { "a number" }
                );
            }
            let x = x.unwrap_or_default();
            if let Some(m) = min
                && x < *m
            {
                return format!("{path} must be at least {}", js_num(*m));
            }
            if let Some(m) = max
                && x > *m
            {
                return format!("{path} must be at most {}", js_num(*m));
            }
            String::new()
        }
        Node::Arr {
            items,
            max_items,
            max_json,
        } => {
            let Some(a) = v.as_array() else {
                return format!("{path} must be a list");
            };
            if let Some(m) = max_items
                && a.len() as f64 > *m
            {
                return format!("{path} has more than {} entries", js_num(*m));
            }
            if max_json.is_some_and(|m| js_json_len(v) as f64 > m) {
                return format!("{path} is too long");
            }
            if let Some(i) = items {
                for (n, x) in a.iter().enumerate() {
                    let e = check_node(t, i, x, &format!("{path}[{n}]"));
                    if !e.is_empty() {
                        return e;
                    }
                }
            }
            String::new()
        }
        Node::Obj {
            props,
            deny,
            max_json,
        } => {
            let Some(o) = v.as_object() else {
                return format!("{path} must be an object");
            };
            if max_json.is_some_and(|m| js_json_len(v) as f64 > m) {
                return format!("{path} is too long");
            }
            let e = check_props(t, props, o, path);
            if !e.is_empty() {
                return e;
            }
            if *deny {
                for k in js_keys(o) {
                    if !props.iter().any(|p| &p.0 == k) {
                        return if path.ends_with(':') {
                            format!("{path} unknown argument {k}")
                        } else {
                            format!("{path}: unknown field {k}")
                        };
                    }
                }
            }
            String::new()
        }
        Node::Union {
            tag,
            props,
            variants,
        } => {
            let Some(o) = v.as_object() else {
                return format!("{path} must be an object");
            };
            let e = check_props(t, props, o, path);
            if !e.is_empty() {
                return e;
            }
            let at = join(path, tag);
            match o.get(tag) {
                None | Some(Value::Null) => format!("{at} is required"),
                Some(Value::String(s)) => match variants.get(s) {
                    Some(def) => match t.defs.get(def) {
                        Some(n) => check_node(t, n, v, path),
                        None => format!("{path}: unknown schema node"),
                    },
                    None => format!("{at} is not a known kind"),
                },
                Some(_) => format!("{at} must be a string"),
            }
        }
    }
}

/// What is wrong with `args` for the op `op`, or "" (v2's `link/ops.js` `check()` text).
pub fn check_args(op: &str, args: Option<&Value>) -> String {
    let t = tables();
    let Some((node, _)) = t.ops.get(op) else {
        return format!("unknown operation: {op}");
    };
    let empty = Value::Object(Map::new());
    let args = match args {
        None | Some(Value::Null) => &empty,
        Some(a) => a,
    };
    check_node(t, node, args, &format!("{op}:"))
}

/// What is wrong with an op's result data, or "" (also when the op's data is not described).
pub fn check_data(op: &str, data: Option<&Value>) -> String {
    let t = tables();
    let Some((_, node)) = t.ops.get(op) else {
        return format!("unknown operation: {op}");
    };
    let Some(node) = node else {
        return String::new();
    };
    match data {
        None | Some(Value::Null) => format!("{op} data is required"),
        Some(d) => check_node(t, node, d, &format!("{op} data")),
    }
}

/// What is wrong with `value` as the type `ty` (a $defs name: Msg, Item, ChatPage, ...), or "".
pub fn validate(ty: &str, value: Option<&Value>) -> String {
    let t = tables();
    let Some(node) = t.defs.get(ty) else {
        return format!("unknown type: {ty}");
    };
    match value {
        None | Some(Value::Null) => format!("{ty} is required"),
        Some(v) => check_node(t, node, v, ty),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_javascript_prints_them() {
        for (x, s) in [
            (1.0, "1"),
            (-0.0, "0"),
            (0.1, "0.1"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (1.5e-7, "1.5e-7"),
            (0.000001, "0.000001"),
            (123.456, "123.456"),
            (-2.5e30, "-2.5e+30"),
            (9007199254740993.0, "9007199254740992"),
        ] {
            assert_eq!(js_num(x), s, "{x}");
        }
    }

    #[test]
    fn json_length_counts_as_javascript_does() {
        let v: Value = serde_json::from_str(r#"{"a":[1.0,"é😀\n\u0001",null,true,1e21]}"#).unwrap();
        // JSON.stringify gives {"a":[1,"é😀\n\u0001",null,true,1e+21]}
        assert_eq!(
            js_json_len(&v),
            r#"{"a":[1,"é😀\n\u0001",null,true,1e+21]}"#.encode_utf16().count()
        );
    }

    #[test]
    fn keys_in_object_keys_order() {
        let v: Value =
            serde_json::from_str(r#"{"b":1,"10":1,"a":1,"2":1,"01":1,"4294967295":1}"#).unwrap();
        let keys: Vec<&str> = js_keys(v.as_object().unwrap())
            .into_iter()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, ["2", "10", "b", "a", "01", "4294967295"]);
    }

    #[test]
    fn checker_on_the_hub_tables_says_what_validate_says() {
        let c = Checker::new(TABLES).unwrap();
        let v: Value = serde_json::from_str(TABLES).unwrap();
        let names: Vec<&String> = v["defs"].as_object().unwrap().keys().collect();
        assert!(names.len() > 10);
        let samples = [
            None,
            Some(serde_json::json!({})),
            Some(serde_json::json!(1)),
            Some(serde_json::json!("x")),
            Some(serde_json::json!([])),
            Some(serde_json::json!({"t": "x", "id": "a"})),
        ];
        for name in names {
            assert!(c.has(name));
            for s in &samples {
                assert_eq!(
                    c.validate(name, s.as_ref()),
                    validate(name, s.as_ref()),
                    "{name} {s:?}"
                );
            }
        }
        assert!(!c.has("NoSuchType"));
        assert_eq!(c.validate("NoSuchType", None), "unknown type: NoSuchType");
    }

    #[test]
    fn checker_tables_need_defs_but_not_ops() {
        let c = Checker::new(r#"{"defs":{"N":{"t":"int","min":1}}}"#).unwrap();
        assert_eq!(c.validate("N", Some(&serde_json::json!(2))), "");
        assert_ne!(c.validate("N", Some(&serde_json::json!(0))), "");
        assert!(Checker::new(r#"{"ops":{}}"#).is_err());
        assert!(Checker::new(r#"{"defs":{},"ops":[]}"#).is_err());
        assert!(Checker::new("{").is_err());
    }
}
