//! The usage windows an account's row lists (`usage`, [`faustiand::limit::usage_windows`]) are
//! Faustian 2's (`usage.js` `claudeWindows`) for the same use: for each case of
//! `testing/oracle/golden/usage-windows.json`, what Claude Code said gives the list v2 gave for
//! the service's answer (its `v2` column, filled by running v2's own function), but for the
//! listed divergences, which give theirs (`hub`) and differ from v2's.

use faustiand::limit;
use serde_json::Value;

/// The same list, a number as a number (v2's 30 is the hub's 30.0).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() < 1e-9
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn an_accounts_usage_windows_are_v2s_for_the_same_use() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/oracle/golden/usage-windows.json");
    let golden: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let now = golden["now"].as_i64().unwrap();
    let at = jiff::Timestamp::from_millisecond(now - 1_000).unwrap();
    let cases = golden["cases"].as_array().unwrap();
    assert!(cases.len() >= 10, "{}", cases.len());
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let said = limit::rate_limit(&c["said"], at).unwrap_or_else(|| panic!("{name}: said"));
        let got = Value::Array(limit::usage_windows(&limit::rate_limit_as_of(&said, now)));
        let v2 = &c["v2"];
        assert!(v2.is_array(), "{name}: run testing/oracle/usage-windows.js");
        if c.get("diverges").is_some() {
            assert!(
                same(&got, &c["hub"]),
                "{name}: the hub's {got}, listed {}",
                c["hub"]
            );
            assert!(
                !same(&got, v2),
                "{name}: listed as diverging, but the same as v2's {v2}"
            );
        } else {
            assert!(c.get("hub").is_none(), "{name}");
            assert!(same(&got, v2), "{name}: the hub's {got}, v2's {v2}");
        }
    }
}
