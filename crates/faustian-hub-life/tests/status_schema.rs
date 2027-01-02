//! `HubStatus`'s JSON Schema (its `JsonSchema` derive, read by faustian-cli's
//! `schema/cli-output.v1.json`) says what the document has: the same fields in the same
//! order, every required one there, and each value of a type the schema allows.

use faustian_hub_life::{FakeClock, HubStatus, Root};
use serde_json::Value;

fn type_word(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_u64() || n.is_i64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[test]
fn the_schema_names_each_field_of_the_document() {
    let dir = tempfile::tempdir().unwrap();
    let status = HubStatus::read(&Root::new(dir.path().join("R")), &FakeClock::new(1_000)).unwrap();
    let doc = serde_json::to_value(&status).unwrap();
    let doc = doc.as_object().unwrap();
    let schema = schemars::schema_for!(HubStatus).to_value();
    let props = schema["properties"].as_object().unwrap();

    let fields: Vec<&String> = doc.keys().collect();
    let named: Vec<&String> = props.keys().collect();
    assert_eq!(
        fields, named,
        "the schema's properties are the document's fields, in order"
    );

    for r in schema["required"].as_array().unwrap() {
        assert!(
            doc.contains_key(r.as_str().unwrap()),
            "{r} is required but not printed"
        );
    }
    for (k, v) in doc {
        let allowed: Vec<&str> = match &props[k]["type"] {
            Value::String(t) => vec![t.as_str()],
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            other => panic!("{k}: no type in the schema ({other})"),
        };
        let t = type_word(v);
        assert!(
            allowed.contains(&t) || (t == "integer" && allowed.contains(&"number")),
            "{k}: {t} is not one of {allowed:?}"
        );
    }
    // A stopped hub's status has its optional fields as null: the schema allows that.
    assert_eq!(doc["running"], false);
    assert!(doc["pid"].is_null());
}
