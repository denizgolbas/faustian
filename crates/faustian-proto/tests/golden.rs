//! The golden cases (schema/tests/golden.json, written by schema/tools/golden.js from v2's own
//! check() and the generated JavaScript checker): this crate must give the same answer to each.

use faustian_proto::{check_args, check_data, validate};
use serde_json::{Map, Value};

fn expand(c: &Value) -> Value {
    let mut input = c.get("input").cloned().unwrap_or(Value::Null);
    if let Some(f) = c.get("fill") {
        let count = f["count"].as_u64().expect("count") as usize;
        let value = if let Some(t) = f.get("text").and_then(Value::as_str) {
            Value::String(t.repeat(count) + f.get("tail").and_then(Value::as_str).unwrap_or(""))
        } else {
            let mut list = vec![f["item"].clone(); count];
            if let Some(Value::Array(tail)) = f.get("tail") {
                list.extend(tail.iter().cloned());
            }
            Value::Array(list)
        };
        let value = match f.get("wrap").and_then(Value::as_str) {
            Some(w) => Value::Object(Map::from_iter([(w.to_string(), value)])),
            None => value,
        };
        input
            .as_object_mut()
            .expect("fill needs object input")
            .insert(f["arg"].as_str().expect("arg").to_string(), value);
    }
    input
}

#[test]
fn every_golden_case() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schema/tests/golden.json"
    ))
    .expect("golden.json");
    let doc: Value = serde_json::from_str(&text).expect("golden.json is JSON");
    let cases = doc["cases"].as_array().expect("cases");
    let mut wrong = Vec::new();
    for c in cases {
        let input = expand(c);
        let got = match c["kind"].as_str() {
            Some("args") => check_args(c["op"].as_str().unwrap(), Some(&input)),
            Some("type") => validate(c["type"].as_str().unwrap(), Some(&input)),
            Some("data") => check_data(c["op"].as_str().unwrap(), Some(&input)),
            k => panic!("unknown case kind {k:?}"),
        };
        let want = c["expect"].as_str().expect("expect");
        if got != want {
            wrong.push(format!(
                "{} {}: want {want:?}, got {got:?}",
                c["kind"],
                c.get("op").or(c.get("type")).unwrap()
            ));
        }
    }
    assert!(cases.len() > 5000, "{} cases", cases.len());
    assert!(
        wrong.is_empty(),
        "{} of {} cases differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}
