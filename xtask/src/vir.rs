//! The validator tables: the IR as compact JSON, read by the three small checkers (Rust
//! `faustian-proto/src/validate.rs`, and the ones in `schema/gen/proto.js` and `protocol.ts`).
//! Node forms (`t` is the node kind):
//!
//! ```text
//! {"t":"any"}                         {"t":"bool"}
//! {"t":"str","max":N,"enum":[..]}      {"t":"int"|"num","min":N,"max":N}
//! {"t":"arr","items":node,"maxItems":N,"maxJson":N}
//! {"t":"obj","props":[[name,node,required]],"deny":true,"maxJson":N}
//! {"t":"ref","to":"Def"}              {"t":"tag","v":"value"}
//! {"t":"union","tag":"kind","props":[...],"variants":{"value":"Def"}}
//! ```

use crate::ir::{Node, Prop, Schema};
use serde_json::{Map, Value, json};

pub struct Tables {
    /// `{"defs": {..}, "ops": {name: {"args": node, "data"?: node}}}`
    pub json: String,
}

fn num(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9.0e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

fn props(p: &[Prop]) -> Value {
    Value::Array(
        p.iter()
            .map(|p| json!([p.name, node(&p.node), p.required]))
            .collect(),
    )
}

pub fn node(n: &Node) -> Value {
    let mut m = Map::new();
    let mut put = |k: &str, v: Value| {
        m.insert(k.to_string(), v);
    };
    match n {
        Node::Any => put("t", json!("any")),
        Node::Bool => put("t", json!("bool")),
        Node::Str { max, enumv, open } => {
            put("t", json!("str"));
            if let Some(x) = max {
                put("max", num(*x));
            }
            // An open enum is not checked: a newer peer may send a value this build has not.
            if let (Some(e), false) = (enumv, open) {
                put("enum", json!(e));
            }
        }
        Node::Int { min, max } | Node::Num { min, max } => {
            put(
                "t",
                json!(if matches!(n, Node::Int { .. }) {
                    "int"
                } else {
                    "num"
                }),
            );
            if let Some(x) = min {
                put("min", num(*x));
            }
            if let Some(x) = max {
                put("max", num(*x));
            }
        }
        Node::Arr {
            items,
            max_items,
            max_json,
        } => {
            put("t", json!("arr"));
            if let Some(i) = items {
                put("items", node(i));
            }
            if let Some(x) = max_items {
                put("maxItems", num(*x));
            }
            if let Some(x) = max_json {
                put("maxJson", num(*x));
            }
        }
        Node::Obj(o) => {
            put("t", json!("obj"));
            put("props", props(&o.props));
            if o.deny {
                put("deny", json!(true));
            }
            if let Some(x) = o.max_json {
                put("maxJson", num(x));
            }
        }
        Node::Ref(r) => {
            put("t", json!("ref"));
            put("to", json!(r));
        }
        Node::Tag(v) => {
            put("t", json!("tag"));
            put("v", json!(v));
        }
        Node::Union(u) => {
            put("t", json!("union"));
            put("tag", json!(u.tag));
            put("props", props(&u.common));
            let mut v = Map::new();
            for (value, def) in &u.variants {
                v.insert(value.clone(), json!(def));
            }
            put("variants", Value::Object(v));
        }
    }
    Value::Object(m)
}

pub fn tables(s: &Schema) -> Tables {
    let mut defs = Map::new();
    for d in &s.defs {
        defs.insert(d.name.clone(), node(&d.node));
    }
    let mut ops = Map::new();
    for o in &s.ops {
        let mut e = Map::new();
        e.insert("args".into(), node(&o.args));
        if let Some(d) = &o.data {
            e.insert("data".into(), node(d));
        }
        ops.insert(o.name.clone(), Value::Object(e));
    }
    let v = json!({ "defs": defs, "ops": ops });
    Tables {
        json: serde_json::to_string(&v).expect("tables serialise"),
    }
}
