//! v2's words for where a chat's work stands (`chatoutcome.js` `words` and `opensAt`), as data:
//! for each `words` case of `testing/oracle/golden/units/chat-outcome.json`, [`words_in`] gives
//! what v2 gave (its `v2` column, filled by `testing/oracle/units-golden.js`; this test never
//! runs v2). The file's other cases are the hub's (`crates/faustiand/tests/v2_units.rs`).

use fa_chat_pane::outcome::{Lang, words_in};
use jiff::{Timestamp, tz::Offset, tz::TimeZone};
use serde_json::Value;

#[test]
fn a_chats_outcome_in_words_is_v2s() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/oracle");
    let read = |p: &str| -> Value {
        serde_json::from_slice(&std::fs::read(root.join(p)).unwrap()).unwrap()
    };
    let golden = read("golden/units/chat-outcome.json");
    assert_eq!(golden["v2_commit"], read("units.json")["v2_commit"]);
    // v2's words were written in Europe/Istanbul, three hours ahead of UTC all year since 2016.
    let tz = TimeZone::fixed(Offset::constant(3));
    let cases: Vec<&Value> = golden["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["fn"] == "words")
        .collect();
    assert!(cases.len() >= 10, "{}", cases.len());
    for c in cases {
        let name = c["name"].as_str().unwrap();
        assert!(
            c.get("diverges").is_none() && c.get("waits").is_none(),
            "{name}"
        );
        let [key, at, now, lang] = c["in"].as_array().unwrap().as_slice() else {
            panic!("{name}");
        };
        let lang = if lang == "tr" { Lang::Tr } else { Lang::En };
        let now = Timestamp::from_millisecond(now.as_i64().unwrap()).unwrap();
        let got = words_in(lang, key.as_str().unwrap(), at.as_i64(), now, &tz);
        let v2 = c["v2"]
            .as_str()
            .unwrap_or_else(|| panic!("{name}: no v2 column; run testing/oracle/units-golden.js"));
        assert_eq!(got, v2, "{name}: the pane's, v2's");
    }
}
