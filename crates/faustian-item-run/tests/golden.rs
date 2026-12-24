//! The Rust side reproduces schema/hub/item-run.cases.json, the golden file the JS hub wrote.

use faustian_item_run::{resolve, Kind};
use serde_json::Value;

const GOLDEN: &str = include_str!("../../../schema/hub/item-run.cases.json");

#[test]
fn same_results_as_the_js_hub() {
    let golden: Value = serde_json::from_str(GOLDEN).expect("golden parses");
    let cases = golden["cases"].as_array().expect("cases");
    assert!(cases.len() >= 20, "the golden file lost its cases");
    let mut failed = vec![];
    for c in cases {
        let kind = Kind::parse(c["kind"].as_str().unwrap()).expect("kind");
        let got = resolve(kind, &c["input"]);
        if got != c["expect"] {
            failed.push(format!(
                "{}\n  want {}\n  got  {}",
                c["name"], c["expect"], got
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn acceptance_examples() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let find = |prefix: &str| {
        golden["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"].as_str().unwrap().starts_with(prefix))
            .unwrap()
            .clone()
    };
    let c = find("RUN-1 item fields");
    let r = resolve(Kind::Start, &c["input"]);
    assert_eq!(r["options"]["model"], "opus");
    assert_eq!(r["options"]["effort"], "high");
    assert_eq!(r["options"]["mode"], "auto");
    assert_eq!(r["options"]["account"], "claude-ravenbord");

    let c = find("RUN-3 all at once");
    let r = resolve(Kind::Start, &c["input"]);
    assert_eq!(r["ok"], false);
    let fields: Vec<&str> = r["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["field"].as_str().unwrap())
        .collect();
    assert_eq!(fields, ["model", "effort", "account"]);

    let c = find("RUN-3 bypassPermissions: default");
    let r = resolve(Kind::Start, &c["input"]);
    assert_eq!(r["options"]["mode"], "default");
    assert_eq!(r["warnings"][0]["field"], "mode");
}
